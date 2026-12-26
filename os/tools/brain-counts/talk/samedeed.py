"""How often the thinking asks for the same deed again within 60 s though nobody spoke in between. usage: samedeed.py RUN…"""
import json,sys,collections,time
tot=collections.Counter()
for run in sys.argv[1:]:
    last={}; line=0; n=collections.Counter(); r=collections.Counter(); t0=t1=None; ex=collections.Counter(); steps=0
    for l in open(f'{run}/bus.jsonl',errors='replace'):
        h=l[:90]
        if '"thought/step"' in h: steps+=1
        if '"hearing/line"' in h:
            d=json.loads(l)
            if d['b'].get('final') and (d['b'].get('words') or '').strip(): line=d['at']
            continue
        if '"act/request"' not in h: continue
        d=json.loads(l); b=d['b']
        if b.get('from')!='thought': continue
        a=b.get('action') or {}; k=a.get('kind'); t0=t0 or d['at']; t1=d['at']
        ar={x:y for x,y in (a.get('args') or {}).items() if x not in('chosen_us','seconds','heard')}
        key=(k,a.get('what') if k!='talk' else 'words',json.dumps(ar,sort_keys=True) if k!='talk' else '')
        if k in('note','talk'): n[k]+=1; continue
        n[k]+=1
        if key in last and d['at']-last[key]<=60000 and line<last[key]: r[k]+=1; ex[(k,a.get('what'),ar.get('to') or '')]+=1
        last[key]=d['at']
    m=(t1-t0)/60000 if t0 and t1 and t1>t0 else 0
    print(f'{run:16s} {m:5.1f} min, steps {steps}, asked for: '+', '.join(f'{k} {v} (again, nobody spoke: {r[k]})' for k,v in n.items() if k not in('note','talk'))+' | '+', '.join(f'{b}{" "+c if c else ""} {v}' for (a,b,c),v in ex.most_common(4)))
    for k in n: tot[k]+=n[k]; tot[k+' again']+=r[k]
print(dict(tot))
