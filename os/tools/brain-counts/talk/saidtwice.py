# the same sentence said twice within one answer (runs from ~/lamp-camera, packed or not): saidtwice.py RUN... [-v]
import json,sys,os,gzip,re
def op(p): return open(p,errors='replace') if os.path.exists(p) else gzip.open(p+'.gz','rt',errors='replace')
v='-v' in sys.argv; tot=[0,0]
for r in [a for a in sys.argv[1:] if a!='-v']:
    A={}
    try: f=op(r+'/bus.jsonl')
    except OSError: print(r,'-'); continue
    for l in f:
        if '"voice/line"' not in l[:60]: continue
        b=json.loads(l)['b']; c=b.get('cut')
        if b.get('app') or b.get('own') or (isinstance(c,dict) and c.get('heard')==0): continue
        d=re.sub(r'(-p\d+)?-s\d+$','',b.get('ask') or '')
        A.setdefault(d,[]).append(b.get('text') or '')
    n=0
    for d,T in A.items():
        S=[re.sub(r'[^a-z0-9 ]','',s.lower()).strip() for t in T for s in re.split(r'(?<=[.!?])\s+',t)]
        S=[s for s in S if len(s.split())>=3]
        if len(set(S))<len(S):
            n+=1
            if v: print('  ',r,'|',' '.join(T)[:200].replace('\n',' '))
    tot[0]+=n; tot[1]+=len(A); print(r,n,'of',len(A))
print('all',tot[0],'of',tot[1])
