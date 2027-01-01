"""How many looks a film asks, of how many pictures each, and how long a find waits for its look: `python3 -B gathers_looks.py PLAYED...`. Beside the same film on a head that asks of each picture by itself."""
import json, re, sys, statistics as st
t=lambda x: x if isinstance(x,str) else '\n'.join(p.get('text','') for p in x)
for P in sys.argv[1:]:
    R=[json.loads(l) for l in open(P.rstrip('/')+'/brain/thought.asked.jsonl')]; z=R[0]['scene_us']/1e6; T=json.load(open(P.rstrip('/')+'/made.thought.json'))['turns']
    kinds={}; late=[]; pics=0
    for r in R:
        m=r['body']['messages']; s=t(m[0]['content']); at=r['scene_us']/1e6-z
        k='several' if 'You get several pictures' in s else 'two' if 'the one you last wrote down, and the one you see now' in s else 'first' if 'this picture is what you see now. Write' in s else None
        if not k: continue
        n=sum(1 for x in m[1:] if not isinstance(x['content'],str) for p in x['content'] if p.get('type')!='text'); pics+=n
        kinds.setdefault(k,[]).append(n)
        i=r.get('turn')
        if i is not None and i<len(T) and T[i].get('whole') and 'when' not in T[i] and 'thing: n' not in T[i]['say'].replace('thing: new','thing: N') : late.append(round(at-T[i]['from_s'],1))
    print(P.split('/')[-2],{k:(len(v),f'{sum(v)} pictures') for k,v in kinds.items()},'a find waits for its look: middle',round(st.median(late),1) if late else None,'longest',max(late,default=None))
