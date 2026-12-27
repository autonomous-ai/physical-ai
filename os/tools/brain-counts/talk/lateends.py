"""How often does the end of an older line come while a newer one is being said (hearing/turn)?  lateends.py RUN..."""
import json,gzip,os,sys,collections
def op(p): return gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
tot=0;late=0;held=[]
for r in sys.argv[1:]:
    cur=None;st=None;last=None;n=0;ln=0
    for l in op(r+'/bus.jsonl'):
        if '"hearing/turn"' not in l[:60]: continue
        e=json.loads(l);b=e['b'] or {}
        k=(b.get('line'),b.get('state'))
        if k==last: continue
        last=k
        if b.get('state')=='ended':
            n+=1
            if cur and b.get('line')!=cur[0] and cur[1] in('speaking','resumed','goes_on','pausing'): ln+=1; held.append((r,b['line'][-8:],cur[0][-8:],cur[1]))
            elif cur and b.get('line')==cur[0]: cur=None
        else: cur=k
    tot+=n;late+=ln
print('ends',tot,'of an older line while a newer one stands open',late); print(held[:12])
