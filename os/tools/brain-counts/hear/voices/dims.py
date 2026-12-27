"""As 'corrected, no middle', but a print counts for as many numbers as it really has, and whoever has spoken much is likelier to speak again (one line, one draw: nothing chosen)."""
from alone import *
from math import lgamma
def learn3(names):
    m,b,w=flat(names); X=[P[(v==a)&(q>55)] for a in names]; Y=np.concatenate([x-x.mean(0) for x in X]); C=Y.T@Y/len(Y); d=np.trace(C)**2/(C**2).sum(); return b,w,d
def grp(X,k,prior=True):
    b,w,d=k; D=X.shape[1]; n=len(X); f=d/D
    ev=lambda ss,sq,c:f*(-.5*D*((c-1)*np.log(w)+np.log(w+c*b))-.5*(sq/w-(b/(w*(w+c*b)))*ss))
    S=X@X.T; z=np.ones(n); Q=np.diag(S).copy(); C=[[i] for i in range(n)]; al=np.ones(n,bool); e=ev(Q,Q,z); lg=np.vectorize(lgamma); LG=np.array([0,0]+[lgamma(i) for i in range(2,2*n+2)])
    while al.sum()>1:
        dg=np.diag(S); A=dg[:,None]+dg[None]+2*S; qq=Q[:,None]+Q[None]; c=z[:,None]+z[None]; G=ev(A,qq,c)-e[:,None]-e[None]
        if prior: G=G+LG[c.astype(int)]-LG[z.astype(int)][:,None]-LG[z.astype(int)][None]
        G[~al]=-np.inf; G[:,~al]=-np.inf; np.fill_diagonal(G,-np.inf); i,j=np.unravel_index(np.argmax(G),G.shape)
        if G[i,j]<=0: break
        S[i]+=S[j]; S[:,i]+=S[:,j]; Q[i]+=Q[j]; z[i]+=z[j]; e[i]=ev(S[i,i],Q[i],z[i]); C[i]+=C[j]; al[j]=False
    o=np.zeros(n,int)
    for a in np.where(al)[0]: o[C[a]]=a+1
    return o
def run3(a):
    t,k,prior,once=a; r=np.zeros(4,int); N=[]; n=0
    for x in range(len(t)):
        h=t[max(0,x-63):x+1]; o=grp(P[h],k,prior); g,me=o[-1-min(10,x):-1],o[-1]
        if once:
            told=[N[x-len(h)+1+i] for i in range(len(h)-1) if o[i]==me]
            if told: N.append(collections.Counter(told).most_common(1)[0][0])
            else: n+=1; N.append(n)
            g,me=N[max(0,x-10):x],N[x]
        for y,gy in zip(t[max(0,x-10):x],g): s=v[y]==v[t[x]]; r[(0 if s else 2)+(0 if gy==me else 1)]+=1
    return r
if __name__=='__main__':
    print('numbers a print really has',{'+'.join(x[:2] for x in c):round(learn3(c)[2]) for c in(VS,VS[:3],VS[3:])})
    with ProcessPoolExecutor(10) as e:
        for loud in(0,55):
            for n in(1,2,3):
                J=[]
                for test in itertools.combinations(VS,n):
                    k=learn3([x for x in VS if x not in test]); J+=[([i for i in t if q[i]>loud],k) for t in (ch1(test[0]) if n>1-1 and n==1 else chunks(test))]
                g=lambda r:f"one's {r[0]/(r[0]+r[1]):.1%} two's {r[2]/max(1,r[2]+r[3]):.1%} wrong {(r[1]+r[2])/r.sum():.1%}"
                print(f'louder than {loud}, {n} people | today',g(sum(e.map(run2,[(t,None,'today') for t,_ in J],chunksize=8))),'| real numbers',g(sum(e.map(run3,[(t,k,False,False) for t,k in J],chunksize=8))),'| and who spoke much',g(sum(e.map(run3,[(t,k,True,False) for t,k in J],chunksize=8))),'| the same, told once',g(sum(e.map(run3,[(t,k,True,True) for t,k in J],chunksize=8))),flush=True)
