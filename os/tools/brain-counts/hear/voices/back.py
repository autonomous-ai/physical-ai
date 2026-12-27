"""At each line: which of the ten lines before it does the lamp take for the same voice? Numbers given once, against all held prints grouped anew at each line."""
from new import *
from concurrent.futures import ProcessPoolExecutor
def group(X,how,k):
    """from single lines up, the two likest groups become one while that explains the prints better than two voices do"""
    n=len(X); D=X.shape[1]; S=X@X.T; C=[[i] for i in range(n)]
    if how[0]=='fits':
        m,b,w=k; Y=X-m
        def ev(s,sq,c): # log evidence of c prints of one voice, their sum s and squares sq
            t=w+c*b; return -.5*D*((c-1)*np.log(w)+np.log(t))-.5*(sq/w-(b/(w*t))*(s@s))
        s=[y for y in Y]; q2=[float(y@y) for y in Y]; e=[ev(s[i],q2[i],1) for i in range(n)]
        G=np.full((n,n),-np.inf)
        for i in range(n):
            for j in range(i): G[i,j]=G[j,i]=ev(s[i]+s[j],q2[i]+q2[j],2)-e[i]-e[j]
        al=list(range(n))
        while len(al)>1:
            i,j=np.unravel_index(np.argmax(G),G.shape)
            if G[i,j]<=0: break
            C[i]+=C[j]; s[i]=s[i]+s[j]; q2[i]+=q2[j]; e[i]=ev(s[i],q2[i],len(C[i])); al.remove(j); G[j,:]=G[:,j]=-np.inf
            for h in al:
                if h!=i: G[i,h]=G[h,i]=ev(s[i]+s[h],q2[i]+q2[h],len(C[i])+len(C[h]))-e[i]-e[h]
        C=[C[i] for i in al]
    else:
        G=S.copy(); np.fill_diagonal(G,-9); al=list(range(n)); z=[1]*n
        while len(al)>1:
            i,j=np.unravel_index(np.argmax(G),G.shape)
            if G[i,j]<how[1]: break
            G[i]=(G[i]*z[i]+G[j]*z[j])/(z[i]+z[j]); G[:,i]=G[i]; G[i,i]=-9; z[i]+=z[j]; C[i]+=C[j]; al.remove(j); G[j,:]=G[:,j]=-9
        C=[C[i] for i in al]
    o=np.zeros(n,int)
    for a,c in enumerate(C): o[c]=a+1
    return o
def run(a):
    t,k,how=a; r=np.zeros(4,int); none=0
    if how[0]=='once': m=how[1](k); N=[m.number(P[i]) or 0 for i in t]
    for x in range(1,len(t)):
        if how[0]=='once': g=N[max(0,x-10):x]; me=N[x]
        else: h=t[max(0,x-63):x+1]; o=group(P[h],how,k); g=o[-1-min(10,x):-1]; me=o[-1]
        for y,gy in zip(t[max(0,x-10):x],g):
            s=v[y]==v[t[x]]; said=me!=0 and gy==me; r[(0 if s else 2)+(0 if said else 1)]+=1
    return r
def T64(k): return Today(64)
def T50(k): return Today(64,.5,.5)
def T55(k): return Today(64,.55,.55)
def F(k): return Fits(k)
if __name__=='__main__':
    ways=dict(today=('once',T64),**{'once, one bar .50':('once',T50),'once, one bar .55':('once',T55),'once, fits':('once',F),'anew, fits':('fits',),'anew, .45':('bar',.45),'anew, .50':('bar',.5),'anew, .55':('bar',.55)})
    J={n:[] for n in ways}
    for test in itertools.combinations(VS,3):
        k=learn([x for x in VS if x not in test])
        for t in chunks(test):
            for n,h in ways.items(): J[n].append((t,k,h))
    print(len(J['today']),'talks of three voices, learnt on the other three')
    with ProcessPoolExecutor(10) as e:
        for n,a in J.items():
            r=sum(e.map(run,a,chunksize=8)); print(f"{n:20s} one person's two lines taken for one: {r[0]/(r[0]+r[1]):.1%}   two people's taken for one: {r[2]/(r[2]+r[3]):.1%}   wrong together {(r[1]+r[2])/r.sum():.1%}")
