# calls with the name where the sound heard it surely and the words have no "lamp" in them: what became of them. numbers, plus the misread beginning (played lines only)
import json,sys,os,re,collections
tot=collections.Counter(); ex=[]
for R in sys.argv[1:]:
    try: cs=[json.loads(l) for l in open(R+'/cases.jsonl')]
    except Exception: continue
    name=[];lines={};ver={};
    for l in open(R+'/bus.jsonl',errors='replace'):
        t=l[:110]
        if '"name/heard"' in t:
            d=json.loads(l); name.append((d['at'],d['b'].get('score') or 0))
        elif '"hearing/line"' in t:
            d=json.loads(l); b=d['b']
            if b.get('final') and (b.get('words') or '').strip(): lines[b['line']]=(d['at'],b['words'])
        elif '"call/verdict"' in t:
            d=json.loads(l); b=d['b']; ver[b.get('line')]=(b.get('settled'),b.get('said_to'),(b.get('called') or {}).get('why'))
    for c in cs:
        for i,s in enumerate(c['said']):
            end=c['said'][i+1]['from'] if i+1<len(c['said']) else (c.get('z') or c['e'])+2500
            if not re.match(r"\s*(hey|hi|ok|okay)[, ]+lamp",s['words'],re.I): continue
            tot['calls']+=1
            near=[(k,at,w) for k,(at,w) in lines.items() if s['from']<at<max(end,s['to']+3500)]
            if any('lamp' in w.lower() for _,_,w in near): tot['name in the words']+=1; continue
            sc=max([x for at,x in name if s['from']<at<s['to']+1200] or [0])
            k='sound sure (0.9)' if sc>=.9 else 'sound over the bar (0.5)' if sc>=.5 else 'not heard at all'
            tot['no name in the words, '+k]+=1
            took=[ver.get(x[0]) for x in near]
            yes=any(v and v[0] and v[2] for v in took[:2])
            tot['  … taken as a call' if yes else '  … not taken']+=1
            ex.append((os.path.basename(R),c['id'],round(sc,2),yes,[w[:44] for _,_,w in near][:1],[v[1] for v in took if v][:1]))
print(json.dumps(tot,indent=0)); 
for e in ex: print(e)
