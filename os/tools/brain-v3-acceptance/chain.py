"""The chain test: follows each real call through the topics, from the words to the end of the answer.
chain.py OUTDIR... [--each]    Reads the runs' cases.jsonl (night-run.py). No word is printed unless --each.
A step is right or it is where the chain breaks first. Nothing is guessed: a step without its message counts as missing."""
import json,sys,os,re,difflib,collections
NUM={w:str(i) for i,w in enumerate("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split())}
NUM.update({"twenty":"20","thirty":"30","forty":"40","fifty":"50","sixty":"60","seventy":"70","eighty":"80","ninety":"90","percent":""})
def norm(s):
    s=re.sub(r"\[\[.*?\]\]","",s).lower().replace("\u2019","").replace("'","").replace("%","")
    return [w for w in (NUM.get(x,x) for x in re.sub(r"[^a-z0-9 ]"," ",s).split()) if w]
def like(heard,said):
    """How much of what was asked was heard, 0 to 1. Its name at the start is left out on both sides: a wrong name is `name/heard`'s matter, not the question's."""
    a,b=norm(heard),norm(said); b=b[2:] if b[:2]==["hey","lamp"] else b[1:] if b[:1]==["lamp"] else b
    return max(difflib.SequenceMatcher(None,a[k:],b,autojunk=False).ratio() for k in range(0,min(len(a),6))) if a and b else 0
STEPS=["its name, by the sound","its light lifts","heard once and right","called, decided once","one mind takes the question","one voice answers","begins within 4 s","said to its end","nothing heard that nobody said","every ask has its end"]
def case(c,told={}):
    """told: every end the whole run has on act/progress, {id: {status}}, so an end after the case still counts."""
    ev=sorted(c['events'],key=lambda x:x['at']); a,e,z=c['a'],c['e'],c['z']; r={}; why={}
    said=" ".join(s['words'] for s in c['said']); s0=c['said'][0]['from'] if c['said'] and c['said'][0].get('from') else a
    of=lambda t,lo,hi:[x for x in ev if x['t']==t and lo<=x['at']<=hi]
    names=of('name/heard',s0-300,e+1500); r[0]=bool(names)
    lifts=[x for x in of('act/request',s0-300,e+2500) if x['b'].get('cause')=='called' and x['b'].get('action',{}).get('kind')=='light']
    r[1]=bool(lifts) and lifts[0]['at']-s0<2200; 
    fin=[x for x in of('hearing/line',s0-500,z) if x['b'].get('final') and (x['b'].get('words') or '').strip()]
    mine=[x for x in fin if x['at']<=e+4000]; good=[x for x in mine if like(x['b']['words'],said)>=.8]
    r[2]=len(good)==1 and len(mine)==1
    if not r[2]: why[2]='no line' if not mine else 'words wrong' if len(mine)==1 else 'cut in pieces or more lines'
    ids={x['b'].get('line') for x in mine}
    v=[x for x in of('call/verdict',s0-500,e+8000) if x['b'].get('line') in ids and x['b'].get('settled')]
    opened=[x for x in v if (x['b'].get('called') or {}).get('open')]
    r[3]=len({x['b']['line'] for x in opened})==1 and all((x['b'].get('called') or {}).get('open') for x in v if x['b']['line']==opened[0]['b']['line']) if opened else False
    asks={x['b']['id']:x['b'] for x in of('act/request',s0-500,z) if x['b'].get('id')}
    say=[i for i,b in asks.items() if b.get('action',{}).get('kind') in('talk','say','speech')]
    thinks=[i for i in say if asks[i].get('from')=='thought']
    pr=[x for x in of('act/progress',s0-500,z+4000) if x['b'].get('kind')=='speech']
    began=[x for x in pr if x['b'].get('status')=='started' and x['at']>e-300]
    r[4]=not thinks
    aloud=[i for i in thinks if 'done' in told.get(i,())]
    r[5]=bool(began) and not aloud
    if not r[5]: why[5]='nobody spoke' if not began else 'the thinking speaks too'
    vs=[x for x in of('voice/state',e-300,z) if x['b'].get('state')=='speaking']
    first=min([x['at'] for x in vs]+[x['at'] for x in began]) if (vs or began) else None
    r[6]=first is not None and first-e<=4000
    cut=[x for x in pr if x['b'].get('status')=='stopped' and x['b'].get('why') in (None,'interrupted') and x['at']>e]
    r[7]=bool(began) and not cut
    r[8]=not [x for x in fin if x['at']>e+4000]
    real=[i for i,b in asks.items() if b.get('action',{}).get('kind') not in('light','feel','note','forget') and b.get('from') in('talk','thought')]
    lost=[i for i in real if not any((str(j)==str(i) or str(j).startswith(str(i)+'-')) and v&{'done','stopped','failed'} for j,v in told.items())]; r[9]=not lost
    if lost: why[9]=asks[lost[0]].get('from')+' '+str(asks[lost[0]]['action'].get('kind'))
    return r,why,(first-e if first else None)
def main():
    each='--each' in sys.argv; dirs=[x for x in sys.argv[1:] if not x.startswith('--')]
    T=collections.Counter(); F=collections.Counter(); W=collections.Counter(); n=whole=core=0
    for d in dirs:
        told={}
        for l in open(os.path.join(os.path.expanduser(d),'bus.jsonl')):
            if '"act/progress"' not in l: continue
            try: x=json.loads(l)
            except Exception: continue
            told.setdefault(str(x['b'].get('id')),set()).add(x['b'].get('status'))
        for l in open(os.path.join(os.path.expanduser(d),'cases.jsonl')):
            try: c=json.loads(l)
            except Exception: continue
            if not c.get('said') or not c.get('events') or not norm(" ".join(s['words'] for s in c['said'])): continue
            r,why,ms=case(c,told); n+=1; bad=[i for i in range(len(STEPS)) if not r[i]]
            for i in range(len(STEPS)): T[i]+=r[i]
            for i,w in why.items(): W[(STEPS[i],w)]+=1
            whole+=not bad; core+=not [i for i in bad if i!=0]; F[STEPS[bad[0]] if bad else 'none']+=1
            if each: print(c['id'],ms,'| breaks:',', '.join(STEPS[i]+(' ('+why[i]+')' if i in why else '') for i in bad) or 'none')
    print(f"{n} real calls; the whole chain right: {whole}; without the name by sound: {core}")
    for i,s in enumerate(STEPS): print(f"  {T[i]:3} of {n}  {s}")
    print('  why:',', '.join(f"{a}: {b} {v}" for (a,b),v in W.most_common(12)))
if __name__=='__main__': main()
