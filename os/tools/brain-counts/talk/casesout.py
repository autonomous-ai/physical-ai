# the cases of a played list for a builder on another of our Macs: my played words, what was heard, judged, decided, felt, asked of acts and light, and said. No memory, no world, no sound. Names given with -x are replaced. Prints every capitalised word so that I can look for names before it goes out
import json,sys,os,re,collections
R=sys.argv[1]; O=sys.argv[2]; X=[x for x in sys.argv[3:] if x!='-x']
KEEP={'hearing/line','call/verdict','mind/decision','act/request','act/progress','voice/line','expression/state','thought/step','light/drawn','light/state','schedule/due','name/heard','voice/state','gate/hold','search/ask/done'}
DROP={'goal','person','who_name','names','known_in_view','people_in_view','recalled','memory'}
def cut(x):
    if isinstance(x,dict): return {k:cut(v) for k,v in x.items() if k not in DROP}
    if isinstance(x,list): return [cut(v) for v in x[:12]]
    if isinstance(x,str):
        for n in X: x=re.sub(r'\b%s\b'%re.escape(n),'NAME',x,flags=re.I)
        return x[:700]
    return x
cs=[json.loads(l) for l in open(R+'/cases.jsonl')]; out=[]; ends=[]
for i,c in enumerate(cs): ends.append(cs[i+1]['said'][0]['from'] if i+1<len(cs) and cs[i+1]['said'] else (c.get('z') or c['e'])+4000)
ev=[]
for l in open(R+'/bus.jsonl',errors='replace'):
    m=re.match(r'\{"t": ?"([^"]+)"',l)
    if m and m.group(1) in KEEP:
        try: d=json.loads(l)
        except Exception: continue
        ev.append((d['at'],d['t'],d['b']))
ev.sort(key=lambda x:x[0]); caps=collections.Counter(); n=0
for i,c in enumerate(cs):
    if not c['said']: continue
    a=c['said'][0]['from']-300; z=ends[i]; row={'id':c['id'],'row':c.get('row'),'kind':c.get('kind'),'want':c.get('want'),'said':[{'words':s['words'],'voice':s.get('voice'),'at_s':round((s['from']-a)/1000,2),'to_s':round((s['to']-a)/1000,2)} for s in c['said']],'events':[]}; last={}
    for at,t,b in ev:
        if not a<=at<z: continue
        k=json.dumps(cut(b),sort_keys=True)
        if t in ('light/drawn','light/state','voice/state','schedule/due','expression/state'):
            kk=re.sub(r'"(at_us|since_us|seq|until_us|now_us)": ?\d+,? ?','',k)
            if last.get(t)==kk: continue
            last[t]=kk
        if t=='name/heard' and (b.get('score') or 0)<.5: continue
        row['events'].append([round((at-a)/1000,2),t,json.loads(k)]); n+=1
        if t in ('voice/line','hearing/line'):
            for w in re.findall(r"(?<![.!?—\"] )(?<!^)\b[A-Z][a-z]{2,}",(b.get('text') or b.get('words') or '')): caps[w]+=1
    out.append(row)
json.dump(out,open(O,'w'),ensure_ascii=False); print(R,len(out),'cases',n,'events',round(os.path.getsize(O)/1e6,2),'MB'); print('capitalised:',dict(caps.most_common(60)))
