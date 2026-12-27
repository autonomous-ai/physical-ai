"""The second piece exactly as it is built: groups anew at each line, a number goes to the group in which most hold it, a group of two or more
without one gets a new one, a line alone keeps what it has if nobody else claims it and else has none. What is told is what stands once this line
is in (the correction told). Also: how often a told number changes."""
from piece import *
def groups(P,b=.00119,w=.000758,d=78.4,la=np.log(.25)):
    n=len(P); S=P@P.T; D=P.shape[1]; C=[[i] for i in range(n)]
    ev=lambda ss,c:-.5*d*((c-1)*np.log(w)+np.log(w+c*b))-.5*d/D*(c/w-b*ss/(w*(w+c*b)))
    while len(C)>1:
        z=np.array([len(c) for c in C],float); M=np.zeros((len(C),n)); 
        for i,c in enumerate(C): M[i,c]=1
        A=M@S@M.T; g=np.diag(A); e=ev(g,z); L=np.array([lgamma(x) for x in range(1,2*n+2)]); lg=lambda c:L[c.astype(int)-1]
        zz=z[:,None]+z[None]; G=ev(g[:,None]+g[None]+2*A,zz)-e[:,None]-e[None]+lg(zz)-lg(z)[:,None]-lg(z)[None]-la; np.fill_diagonal(G,-np.inf)
        i,j=np.unravel_index(np.argmax(G),G.shape)
        if G[i,j]<=0: break
        i,j=min(i,j),max(i,j); C[i]+=C.pop(j)
    return C
class Lately:
    def __init__(s,k=None): s.h=[]; s.n=0; s.k=k; s.changed=0; s.told=0
    def hear(s,of,p):
        s.h=s.h[-63:]+[[of,None,p]]; C=groups(np.array([x[2] for x in s.h]),*(s.k or ())); was=[x[1] for x in s.h]; new={}
        claims=sorted(((-sum(was[i]==v for i in c),v,g) for g,c in enumerate(C) for v in {was[i] for i in c if was[i]}))
        used=set()
        for _,v,g in claims:
            if g not in new and v not in used: new[g]=v; used.add(v)
        for g,c in enumerate(C):
            if g not in new and len(c)>1: s.n+=1; new[g]=s.n
            for i in c: s.h[i][1]=new.get(g)
        s.changed+=sum(a!=x[1] for a,x in zip(was[:-1],s.h)); s.told+=1; return s.h[-1][1]
def r8(a):
    t,k,own=a; X=PR['speech']; m=Lately(None if own else k); r=np.zeros(6,int); last={}
    for x,i in enumerate(t):
        me=m.hear(x,X[i]) if SEC[i]>=1.2 else None
        for o,vv,_ in m.h: last[o]=vv
        for y in range(max(0,x-10),x):
            g=last.get(y); r[(0 if v[t[y]]==v[i] else 3)+(2 if not me or not g else 0 if g==me else 1)]+=1
    return np.append(r,[m.changed,m.told])
if __name__=='__main__':
    with ProcessPoolExecutor(12) as e:
        for own in(False,True):
            for n in(1,2,3):
                J=[]
                for test in itertools.combinations(VS,n):
                    k=learnw([x for x in VS if x not in test],'speech'); J+=[(t,k,own) for t in (ch1(test[0]) if n==1 else chunks(test))]
                r=sum(e.map(r8,J,chunksize=4)); s,d=r[:3],r[3:6]; pc=lambda a,b:f'{a/max(1,b):.1%}'
                print('the built-in values' if own else 'values of the others',n,f"| WRONG {pc(s[1]+d[0],r[:6].sum())} not known {pc(s[2]+d[2],r[:6].sum())} | one's as two's {pc(s[1],s.sum())} two's as one's {pc(d[0],d.sum())} | earlier lines corrected per line {r[6]/r[7]:.2f}",flush=True)
