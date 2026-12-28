"""The same question put as odds: how sure is it that the second line isn't the caller's? The earlier lines are grouped as today; the call and the line behind it are then weighed against every person and a new one, together.
odds.py   Printed: how often P(another) is at least 0.98 (the bar itself: 2 in 100 wrong), with today's one spread and with each print's own (lesssure.py)."""
import sys,os,collections,random,itertools
V='/Users/autonomous/harnesses/hear-m2/keep/s/voices/'; sys.path.insert(0,V)
import numpy as np
from lesssure import grpw,load,learn,K,LA
from concurrent.futures import ProcessPoolExecutor
def ev(Y,h,idx):
    b,w,d=K; D=Y.shape[1]; f=d/D; p=1/(w*h[idx]); s=(Y[idx]*p[:,None]).sum(0); P=p.sum(); q=(p*(Y[idx]**2).sum(1)).sum()
    return f*(-.5*D*(np.log(w*h[idx]).sum()+np.log(1+b*P))-.5*(q-(s@s)*b/(1+b*P)))
def another(Y,h):
    n=len(Y); i,j=n-2,n-1; o=grpw(Y[:n-2],h[:n-2]); C=[np.where(o==k)[0].tolist() for k in set(o.tolist())]; E={k:ev(Y,h,np.array(c)) for k,c in enumerate(C)}; L=[]
    new=lambda *x: ev(Y,h,np.array(x))+LA
    for a in range(len(C)+1):
        for b in range(len(C)+2):
            if a==len(C) and b==len(C)+1 or a<len(C) and b==len(C)+1: continue
            if a<len(C):
                if a==b: l=ev(Y,h,np.array(C[a]+[i,j]))-E[a]+np.log(len(C[a]))+np.log(len(C[a])+1); s=1
                else: l=ev(Y,h,np.array(C[a]+[i]))-E[a]+np.log(len(C[a])); l+=ev(Y,h,np.array(C[b]+[j]))-E[b]+np.log(len(C[b])) if b<len(C) else new(j); s=0
                L.append((l,s))
            else:
                if b==len(C): L.append((new(i,j),1)); L.append((new(i)+new(j),0))
                else: L.append((new(i)+ev(Y,h,np.array(C[b]+[j]))-E[b]+np.log(len(C[b])),0))
    l=np.array([x[0] for x in L]); s=np.array([x[1] for x in L]); p=np.exp(l-l.max()); return float((p*(1-s)).sum()/p.sum())
def rows(a):
    name,call,then,hist,other,(A,R),g_,mid,n,seed=a; Z,N,v,X=load(); g=random.Random(seed); I={k:[i for i in range(len(v)) if v[i]==k] for k in(A,R)}; M={0:(Z['m0'],Z['w0'],N['m0']),6:(Z['m6'],Z['w6'],N['m6'])}; r=[]
    for _ in range(n):
        a=g.sample(I[A],12); b=g.sample(I[R],8)
        def piece(i,m):
            if m is None: return X[i],N['x'][i]
            Q,W,L=M[m]; k=[j for j in range(len(W)) if v[W[j][0]]==A and v[W[j][1]]==R and W[j][0] not in a[2:] and W[j][1] not in b]
            if not k: return None
            j=g.choice(k); return Q[j],L[j]
        H=[(X[i],N['x'][i]) for i in a[2:2+hist]+b[:g.choice((1,2,3,4))]]; g.shuffle(H); p=piece(a[0],call); q=piece(b[7],None) if other else piece(a[1],then)
        if p is None or q is None: continue
        H+=[p,q]; Y=np.array([h[0] for h in H]); L=np.array([h[1] for h in H]); r.append((another(Y,np.ones(len(L))),another(Y,(L/mid)**-g_)))
    return name,r
if __name__=='__main__':
    os.chdir(V+'g_first'); Z,N,v,X=load(); VS=sorted(k for k in set(v) if k!='-'); G={p:learn([x for x in VS if x not in p]) for p in itertools.permutations(VS,2)}; C=[]
    for h in(0,6):
        for name,c,t_,o in(('both alone',None,None,0),('a softer voice in the second',None,6,0),('one as loud in the second',None,0,0),('one as loud in the call',0,None,0),('one as loud in both',0,0,0),('REALLY another',None,None,1),('REALLY another, one as loud in the call',0,None,1)): C.append((f'heard {h} times | {name}',c,t_,h,o))
    with ProcessPoolExecutor(8) as e: R=list(e.map(rows,[(*c,p,*G[p],35,i) for c in C for i,p in enumerate(G)]))
    for c in C:
        x=np.array([y for n,r in R if n==c[0] for y in r]); print(f'{c[0]:58}{len(x):5} | '+' | '.join(f"{n}: over .5 {(x[:,k]>.5).mean():5.1%} .9 {(x[:,k]>=.9).mean():5.1%} .98 {(x[:,k]>=.98).mean():5.1%} .999 {(x[:,k]>=.999).mean():5.1%}" for k,n in((0,'one spread'),(1,'its own'))))
