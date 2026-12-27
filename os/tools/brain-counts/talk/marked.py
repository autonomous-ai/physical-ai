"""What becomes of a move or light written as a mark into the words of an answer: act/request with `when`
waits for voice/phrase {of, mark}. Run from ~/lamp-camera: marked.py RUN... [-v] (packed runs through z.py)."""
import json,sys,os
from collections import Counter,defaultdict
runs=[a for a in sys.argv[1:] if a!='-v']; v='-v' in sys.argv
tot=Counter()
for run in runs:
    p=os.path.join(run,'bus.jsonl')
    try: f=open(p,errors='replace')
    except Exception as e: print(run,'no bus',e); continue
    req={}; phr=set(); nphr=0; end={}; turns={}
    for l in f:
        if '"act/request"' not in l and '"voice/phrase"' not in l and '"act/turns"' not in l and '"act/progress"' not in l: continue
        try: e=json.loads(l)
        except Exception: continue
        t=e.get('t'); b=e.get('b') or {}
        if t=='voice/phrase': nphr+=1; phr.add((b.get('of'),b.get('mark')))
        elif t=='act/request' and b.get('when'): req[b['id']]=(e.get('at'),b['action'].get('kind'),b['action'].get('what'),b['when'].get('of'),b['when'].get('mark'))
        elif t=='act/turns':
            for x in ([b] if 'turn' in b else b.get('turns',[])): 
                if x.get('id'): turns[x['id']]=(x.get('turn'),x.get('why'))
        elif t=='act/progress' and b.get('id'):
            if b.get('status') in ('done','failed','stopped'): end[b['id']]=(b.get('status'),b.get('why'))
    c=Counter()
    for i,(at,k,w,of,m) in req.items():
        r=turns.get(i) or ('-',None); 
        c[('announced' if (of,m) in phr else 'never announced',k,str(r[0]),str(r[1]))]+=1
        if v: print('   ',run,i[-12:],k,w,m,'announced' if (of,m) in phr else 'NOT announced',r,end.get(i))
    print(run,'marks',len(req),'phrases on the bus',nphr,'|',dict(('/'.join(k),n) for k,n in c.most_common(8))); tot+=c
print('ALL',sum(tot.values())); [print('  ',n,'/'.join(k)) for k,n in tot.most_common(20)]
