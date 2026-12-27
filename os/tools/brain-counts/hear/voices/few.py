"""How many voices a home is taken to have (the one thing that is assumed), against what it costs; and whom a split concerns."""
from dims import *
import dims
def grpa(X,k,la,full=False):
    b,w,d=k; D=X.shape[1]; n=len(X); f=d/D
    ev=lambda ss,sq,c:f*(-.5*D*((c-1)*np.log(w)+np.log(w+c*b))-.5*(sq/w-(b/(w*(w+c*b)))*ss))
    S=X@X.T; z=np.ones(n); Q=np.diag(S).copy(); C=[[i] for i in range(n)]; al=np.ones(n,bool); e=ev(Q,Q,z); LG=np.array([0,0]+[lgamma(i) for i in range(2,2*n+2)])
    while al.sum()>1:
        dg=np.diag(S); A=dg[:,None]+dg[None]+2*S; c=z[:,None]+z[None]; G=ev(A,Q[:,None]+Q[None],c)-e[:,None]-e[None]+LG[c.astype(int)]-LG[z.astype(int)][:,None]-LG[z.astype(int)][None]-la
        G[~al]=-np.inf; G[:,~al]=-np.inf; np.fill_diagonal(G,-np.inf); i,j=np.unravel_index(np.argmax(G),G.shape)
        if G[i,j]<=0: break
        S[i]+=S[j]; S[:,i]+=S[:,j]; Q[i]+=Q[j]; z[i]+=z[j]; e[i]=ev(S[i,i],Q[i],z[i]); C[i]+=C[j]; al[j]=False
    o=np.zeros(n,int)
    for a in np.where(al)[0]: o[C[a]]=a+1
    return o
def r4(a):
    t,k,la=a; r=np.zeros(6,int)
    for x in range(1,len(t)):
        h=t[max(0,x-63):x+1]; o=grpa(P[h],k,la); me=o[-1]; al=(o==me).sum()==1
        for y,gy in zip(t[max(0,x-10):x],o[-1-min(10,x):-1]):
            s=v[y]==v[t[x]]; r[(0 if s else 2)+(0 if gy==me else 1)]+=1
            if s and gy!=me: r[4 if al or (o==gy).sum()==1 else 5]+=1
    return r
if __name__=='__main__':
    J={}
    for n in(1,2,3):
        J[n]=[]
        for test in itertools.combinations(VS,n):
            k=learn3([x for x in VS if x not in test]); J[n]+=[(t,k) for t in (ch1(test[0]) if n==1 else chunks(test))]
    with ProcessPoolExecutor(10) as e:
        for al in(1,.1,.01,1e-3,1e-5):
            out=[]
            for n in J: r=sum(e.map(r4,[(t,k,np.log(al)) for t,k in J[n]],chunksize=8)); out.append(f"{n}: one's {r[0]/(r[0]+r[1]):.1%} two's {r[2]/max(1,r[2]+r[3]):.1%} wrong {(r[1]+r[2])/r[:4].sum():.1%} (a single line apart {r[4]/max(1,r[1]):.0%} of the splits)")
            print('a new voice',al,'|',' | '.join(out),flush=True)
