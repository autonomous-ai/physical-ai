"""Can the prints tell the voices apart, and how many lines of a voice does it take? Pairs of one talk (45 minutes)."""
from today import *
v=np.array([r['voice'] for r in R]); t=np.array([r['start'] for r in R]); V=sorted(set(v)); near=(abs(t[:,None]-t[None])<45*60e6)&np.triu(np.ones((len(R),)*2,bool),1)
def eer(s,d):
    x=np.sort(np.concatenate([s,d])); x=x[::max(1,len(x)//4000)]; a=np.searchsorted(np.sort(s),x)/len(s); b=1-np.searchsorted(np.sort(d),x)/len(d); i=np.argmin(abs(a-b)); return round(float((a[i]+b[i])/2),3),round(float(x[i]),2)
U=lambda x:x/np.linalg.norm(x,axis=-1,keepdims=True)
mu={a:P[v==a].mean(0) for a in V}
def pairs(center):
    s=[];d=[];per={}
    for i,a in enumerate(V):
        for b in V[i:]:
            c=np.mean([mu[x] for x in V if x not in(a,b)],0) if center else 0
            A,B=np.where(v==a)[0],np.where(v==b)[0]; S=U(P[A]-c)@U(P[B]-c).T; m=(near|near.T)[np.ix_(A,B)]
            if a==b: m&=np.triu(np.ones(m.shape,bool),1); s.append(S[m]); per[a]=S[m]
            else: d.append(S[m]); per[a,b]=S[m]
    return np.concatenate(s),np.concatenate(d),per
for n,c in(('as today',0),("less what all other voices share",1)):
    s,d,per=pairs(c); print(n,'equal error',eer(s,d),'one',np.percentile(s,[10,50]).round(2),'two',np.percentile(d,[50,90]).round(2)); print('   worst pairs',sorted((( round(float(eer(np.concatenate([per[a],per[b]]),per[a,b])[0]),2),a,b) for i,a in enumerate(V) for b in V[i+1:]),reverse=True)[:6])
# against a voice's k earlier lines, averaged
rng=np.random.default_rng(1)
for c in(0,1):
    for k in(1,3,8):
        s=[];d=[]
        for a in V:
            for b in V:
                m=np.mean([mu[x] for x in V if x not in(a,b)],0) if c else 0; X=U(P[v==a]-m); Y=U(P[v==b]-m)
                for _ in range(300):
                    y=Y[rng.choice(len(Y),k,False)]; x=X[rng.integers(len(X))]; (s if a==b else d).append(float(x@U(y.mean(0))))
        s,d=np.array(s),np.array(d); print('centred' if c else 'today  ',k,'earlier lines: equal error',eer(s,d))
# is what's wrong the quiet lines, or the build? by loudness, by day
q=np.array([r['loud'] for r in R]); S=P@P.T
for lo,hi in((0,45),(45,50),(50,55),(55,60),(60,90)):
    m=(q>=lo)&(q<hi); M=near&np.outer(m,m); 
    if M.sum()>500: e=S[M&(v[:,None]==v[None])]; f=S[M&(v[:,None]!=v[None])]; print('loud',lo,hi,m.sum(),'lines, equal error',eer(e,f),'one',np.percentile(e,[10,50]).round(2),'two',np.percentile(f,[50,90]).round(2))
