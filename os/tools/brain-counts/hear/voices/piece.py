"""The pieces as they'd be built, on the same lines. A line with less than 1.2 s of speech gets no number in the new ones (today's 1.5 s held 0.3 s of quiet)."""
from few import *
PR={w:np.array([(lambda p:p/np.linalg.norm(p))(np.array(r['print'])) for r in json.load(open(f'../g_{w}/prints.json')) if r['voice'] in VS]) for w in('first','speech','all')}; SEC=np.array([r['secs'] for r in R])
def r6(a):
    t,k,w,how,least=a; X=PR[w]; r=np.zeros(6,int); N=[]; m=Today(64)
    has=[SEC[i]>=least for i in t]
    if how=='once': N=[(m.number(X[i]) or 0) if h else 0 for i,h in zip(t,has)]
    for x in range(1,len(t)):
        lo=max(0,x-10)
        if how=='once': g,me=N[lo:x],N[x]
        else:
            idx=[j for j in range(max(0,x-63),x+1) if has[j]]; G=dict.fromkeys(range(lo,x+1),0)
            if len(idx)>1:
                o=grpa(X[[t[j] for j in idx]],k,np.log(.25)); c=collections.Counter(o.tolist()); G.update({j:0 if c[g]==1 else int(g) for j,g in zip(idx,o)})
            g,me=[G[j] for j in range(lo,x)],G[x]
        for y,gy in zip(t[lo:x],g): r[(0 if v[y]==v[t[x]] else 3)+(2 if not me or not gy else 0 if gy==me else 1)]+=1
    return r
def learnw(names,w):
    global P
    import dims,wire,new
    X=PR[w]; ok=SEC>1.2; M=np.array([X[(v==a)&ok].mean(0) for a in names]); Y=np.concatenate([X[(v==a)&ok]-m for a,m in zip(names,M)]); C=Y.T@Y/len(Y); return (M**2).sum()/len(M)/X.shape[1],np.trace(C)/X.shape[1],np.trace(C)**2/(C**2).sum()
if __name__=='__main__':
    print(len(R),'lines, no number in the new ones',int((SEC<1.2).sum()))
    with ProcessPoolExecutor(10) as e:
        for name,w,how,least in(('today','first','once',0),('speech alone','speech','once',1.2),('and grouped','speech','anew',1.2),('and all its speech','all','anew',1.2)):
            for n in(1,2,3):
                J=[]
                for test in itertools.combinations(VS,n):
                    k=learnw([x for x in VS if x not in test],w); J+=[(t,k,w,how,least) for t in (ch1(test[0]) if n==1 else chunks(test))]
                r=sum(e.map(r6,J,chunksize=8)); s,d=r[:3],r[3:]; pc=lambda a,b:f'{a/max(1,b):.1%}'
                print(f"{name:19s} {n} | one's as two's {pc(s[1],s.sum())}, not known {pc(s[2],s.sum())} | two's as one's {pc(d[0],d.sum())}, not known {pc(d[2],d.sum())} | WRONG {pc(s[1]+d[0],r.sum())} not known {pc(s[2]+d[2],r.sum())}",flush=True)
