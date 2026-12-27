"""Is a correction needed, or is it enough to look anew for the newest line and leave the numbers told before? And for one, two, three, six people; and without a middle that must be shipped."""
from back import *
def once_anew(t,k):
    """numbers as they'd be told: the newest line's group is looked at anew, its number is the one most of the group's lines were told"""
    N=[];n=0
    for x in range(len(t)):
        h=t[max(0,x-63):x+1]; o=group(P[h],('fits',),k); told=[N[x-len(h)+1+i] for i in range(len(h)-1) if o[i]==o[-1]]
        if told: N.append(collections.Counter(told).most_common(1)[0][0])
        else: n+=1; N.append(n)
    return N
def run2(a):
    t,k,way=a; r=np.zeros(4,int); more=0
    if way=='today': m=Today(64); N=[m.number(P[i]) or 0 for i in t]
    if way=='told once': N=once_anew(t,k)
    for x in range(len(t)):
        if way=='corrected': h=t[max(0,x-63):x+1]; o=group(P[h],('fits',),k); g,me=o[-1-min(10,x):-1],o[-1]
        else: g=N[max(0,x-10):x]; me=N[x]
        for y,gy in zip(t[max(0,x-10):x],g): s=v[y]==v[t[x]]; said=me!=0 and gy==me; r[(0 if s else 2)+(0 if said else 1)]+=1
    return r
def flat(names):
    m,b,w=learn(names); M=np.array([P[(v==a)&(q>55)].mean(0) for a in names]); return 0*m,(M**2).sum()/len(M)/P.shape[1],w
if __name__=='__main__':
    with ProcessPoolExecutor(10) as e:
        for n in (1,2,3):
            for mid,L in(('',learn),(', no middle',flat)):
                J=[]
                for test in itertools.combinations(VS,n):
                    k=L([x for x in VS if x not in test]); T=chunks(test) if n>1 else [c[i:i+60] for c in [[i for i in np.where(v==test[0])[0]]] for i in range(0,len(c),60)]; J+=[(t,k) for t in T]
                for way in(('today','told once','corrected') if not mid else ('corrected',)):
                    r=sum(e.map(run2,[(t,k,way) for t,k in J],chunksize=8)); print(f"{n} people, {way+mid:22s} one's two lines for one {r[0]/(r[0]+r[1]):.1%}   two people's for one {r[2]/max(1,r[2]+r[3]):.1%}   wrong {(r[1]+r[2])/r.sum():.1%}",flush=True)
