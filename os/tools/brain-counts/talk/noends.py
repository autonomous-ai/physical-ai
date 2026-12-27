"""Asks of act/request (and the door's) with no end on act/progress within the run: noends.py RUN..."""
import json,gzip,os,sys
def op(p): return gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
tot=0
for r in sys.argv[1:]:
    A={};E={};T={};last=0
    for l in op(r+'/bus.jsonl'):
        h=l[:70]
        if '"act/request"' in h:
            e=json.loads(l);b=e['b'] or {};i=b.get('id'); A.setdefault(i,(e['at'],b)); last=e['at']
        elif '"act/progress"' in h:
            e=json.loads(l);b=e['b'] or {};last=e['at']
            if b.get('status') in('done','stopped','failed','dropped') or b.get('why'): E.setdefault(b.get('id'),[]).append((e['at'],b.get('kind'),b.get('status'),b.get('why')))
        elif '"act/turns"' in h:
            e=json.loads(l);b=e['b'] or {}; T.setdefault(b.get('id'),[]).append((e['at'],b.get('turn'),b.get('why')))
    n=0
    for i,(at,b) in A.items():
        tot+=1
        if i in E: continue
        if any(t[1]=='passed' for t in T.get(i,[])): continue
        n+=1
        a=b.get('action') or {}
        print(r,'| left',round((last-at)/1000),'s before the end |',i[-34:],'|',b.get('from'),a.get('kind'),a.get('what') if a.get('kind')!='talk' else '…','| turns',[(t[1],t[2]) for t in T.get(i,[])],'| when',bool(b.get('when')))
print('asks',tot)
