from wire import *
def ch1(a):
    T=[]
    for i in np.where(v==a)[0]:
        if not T or R[i]['start']-R[T[-1][0]]['start']>45*60e6: T.append([])
        T[-1].append(int(i))
    return [t for t in T if len(t)>=6]
if __name__=='__main__':
    with ProcessPoolExecutor(10) as e:
        for loud in (0,55):
            for way in('today','told once','corrected','corrected, no middle'):
                J=[]
                for a in VS:
                    k=(flat if 'middle' in way else learn)([x for x in VS if x!=a]); J+=[([i for i in t if q[i]>loud],k,way.split(',')[0],a) for t in ch1(a)]
                Z=list(e.map(run2,[j[:3] for j in J],chunksize=4)); r=sum(Z); per={a:sum((z for z,j in zip(Z,J) if j[3]==a),np.zeros(4,int)) for a in VS}
                print(f"one alone, louder than {loud}, {way:22s} {len(J)} talks: told as two in {r[1]/r.sum():.1%}",{str(a)[:3]:f'{x[1]/x.sum():.0%}' for a,x in per.items()},flush=True)
    # what splits one person: how alike are neighbours in time against later ones, and by loudness of the voice
    t=np.array([r['start'] for r in R]); S=P@P.T; ok=q>55; same=(v[:,None]==v[None])&np.outer(ok,ok)&np.triu(np.ones(S.shape,bool),1); dt=abs(t[:,None]-t[None])/6e7
    for lo,hi in((0,1),(1,5),(5,15),(15,45),(45,1e9)): m=same&(dt>=lo)&(dt<hi); print(f'minutes apart {lo}-{hi:g}: one voice',np.percentile(S[m],[5,10,50]).round(2),'below .45:',f'{(S[m]<.45).mean():.1%}')
