"""Radio's idea: a print that comes out short counts as a less certain one in the grouping, in place of being believed as much as a clean one. No line is dropped, no bar.
Each piece gets its own spread w_i = w * (length_i / the usual length)^-g; g is learnt from the four voices that aren't in the test. g = 0 is today.  lesssure.py"""
import sys,os,collections,random,itertools
V='/Users/autonomous/harnesses/hear-m2/keep/s/voices/'; sys.path[:0]=[V+'g_first',V,V+'../people']
import numpy as np
from math import lgamma
from concurrent.futures import ProcessPoolExecutor
K=(.00119,.000758,78.4); LA=np.log(.25)
def grpw(X,h,k=K,la=LA):
    """grpa with a spread of its own for each piece (h, 1 = the usual)"""
    b,w,d=k; D=X.shape[1]; n=len(X); f=d/D; p=1/(w*h); Y=X*p[:,None]; S=Y@Y.T; q=p*(X*X).sum(1); P=p.copy(); z=np.ones(n)
    LW=np.log(w*h)
    ev=lambda ss,P,q,lw:f*(-.5*D*(lw+np.log(1+b*P))-.5*(q-ss*b/(1+b*P)))
    e=ev(np.diag(S),P,q,LW); C=[[i] for i in range(n)]; al=np.ones(n,bool); LG=np.array([0,0]+[lgamma(i) for i in range(2,2*n+2)])
    while al.sum()>1:
        dg=np.diag(S); A=dg[:,None]+dg[None]+2*S; c=z[:,None]+z[None]; G=ev(A,P[:,None]+P[None],q[:,None]+q[None],LW[:,None]+LW[None])-e[:,None]-e[None]+LG[c.astype(int)]-LG[z.astype(int)][:,None]-LG[z.astype(int)][None]-la
        G[~al]=-np.inf; G[:,~al]=-np.inf; np.fill_diagonal(G,-np.inf); i,j=np.unravel_index(np.argmax(G),G.shape)
        if G[i,j]<=0: break
        S[i]+=S[j]; S[:,i]+=S[:,j]; q[i]+=q[j]; P[i]+=P[j]; LW[i]+=LW[j]; z[i]+=z[j]; e[i]=ev(S[i,i],P[i],q[i],LW[i]); C[i]+=C[j]; al[j]=False
    o=np.zeros(n,int)
    for a in np.where(al)[0]: o[C[a]]=a+1
    return o
def load():
    Z=np.load(V+'another_p.npz'); N=np.load(V+'another_n.npz'); return Z,N,Z['v'],Z['x']
def learn(tr):
    Z,N,v,X=load(); xs=[];ys=[]; mid=np.median(N['x'][np.isin(v,tr)])
    for a in tr:
        I=np.where(v==a)[0]; m=X[I].mean(0); xs+=list(np.log(N['x'][I]/mid)); ys+=list(np.log(((X[I]-m)**2).sum(1)*len(I)/(len(I)-1)))
        for q in('0','6'):
            W=Z['w'+q]; J=[j for j in range(len(W)) if v[W[j][0]]==a and v[W[j][1]] in tr]; xs+=list(np.log(N['m'+q][J]/mid)); ys+=list(np.log(((Z['m'+q][J]-m)**2).sum(1)))
    s=np.polyfit(xs,ys,1); return max(0,-s[0]),mid
def rows(a):
    name,call,then,hist,other,(A,R),g_,mid,n,seed=a; Z,N,v,X=load(); g=random.Random(seed); I={k:[i for i in range(len(v)) if v[i]==k] for k in(A,R)}; M={0:(Z['m0'],Z['w0'],N['m0']),6:(Z['m6'],Z['w6'],N['m6'])}; r=collections.Counter()
    for _ in range(n):
        a=g.sample(I[A],12); b=g.sample(I[R],8)
        def piece(i,m):
            if m is None: return X[i],N['x'][i]
            Q,W,L=M[m]; k=[j for j in range(len(W)) if v[W[j][0]]==A and v[W[j][1]]==R and W[j][0] not in a[2:] and W[j][1] not in b]
            if not k: return None
            j=g.choice(k); return Q[j],L[j]
        H=[(X[i],N['x'][i]) for i in a[2:2+hist]+b[:g.choice((1,2,3,4))]]; g.shuffle(H); p=piece(a[0],call); q=piece(b[7],None) if other else piece(a[1],then)
        if p is None or q is None: continue
        H+=[p,q]; Y=np.array([h[0] for h in H]); L=np.array([h[1] for h in H]); r['n']+=1
        for key,h in(('today',np.ones(len(L))),('less',(L/mid)**-g_)):
            o=grpw(Y,h); c=collections.Counter(o.tolist()); i,j=len(o)-2,len(o)-1; r[key,'same' if o[i]==o[j] else 'another' if c[o[i]]>1 and c[o[j]]>1 else 'not known']+=1
    return name,r
if __name__=='__main__':
    os.chdir(V+'g_first'); from few import grpa
    Z,N,v,X=load(); VS=sorted(k for k in set(v) if k!='-'); t=np.arange(0,40); assert len(set(zip(grpa(X[t],K,LA).tolist(),grpw(X[t],np.ones(40)).tolist())))==len(set(grpa(X[t],K,LA).tolist()))
    G={p:learn([x for x in VS if x not in p]) for p in itertools.permutations(VS,2)}; print('g learnt, smallest to largest',round(min(x[0] for x in G.values()),1),round(max(x[0] for x in G.values()),1))
    C=[]
    for name,c,t_,o in(('both alone',None,None,0),('a softer voice in the second',None,6,0),('one as loud in the second',None,0,0),('one as loud in the call',0,None,0),('one as loud in both',0,0,0),('REALLY another',None,None,1),('REALLY another, one as loud in the call',0,None,1)): C.append((name,c,t_,6,o))
    with ProcessPoolExecutor(8) as e: R=list(e.map(rows,[(*c,p,*G[p],35,i) for c in C for i,p in enumerate(G)]))
    for c in C:
        t_=sum((r for n,r in R if n==c[0]),collections.Counter()); n=t_['n']; print(f'{c[0]:42}{n:5}',*(f"| {k}: another {t_[k,'another']/n:5.1%} same {t_[k,'same']/n:5.1%} not known {t_[k,'not known']/n:5.1%}" for k in('today','less')))
