"""Is the correction still needed? The groups looked at anew at each line, its number the one most of its group were told, nothing told again."""
from piece import *
def r7(a):
    t,k,w,least=a; X=PR[w]; r=np.zeros(6,int); has=[SEC[i]>=least for i in t]; N=[];n=0; ch=0; pre=None
    for x in range(len(t)):
        idx=[j for j in range(max(0,x-63),x+1) if has[j]]; me=0
        if has[x] and len(idx)>1:
            o=grpa(X[[t[j] for j in idx]],k,np.log(.25)).tolist(); mates=[j for j,g in zip(idx,o) if g==o[-1] and j!=x]
            if mates:
                told=[N[j] for j in mates if N[j]]
                if told: me=collections.Counter(told).most_common(1)[0][0]
                else: n+=1; me=n
        N.append(me); lo=max(0,x-10)
        if x:
            for y in range(lo,x): r[(0 if v[t[y]]==v[t[x]] else 3)+(2 if not me or not N[y] else 0 if N[y]==me else 1)]+=1
    return r
if __name__=='__main__':
    with ProcessPoolExecutor(10) as e:
        for n in(1,2,3):
            J=[]
            for test in itertools.combinations(VS,n):
                k=learnw([x for x in VS if x not in test],'speech'); J+=[(t,k,'speech',1.2) for t in (ch1(test[0]) if n==1 else chunks(test))]
            r=sum(e.map(r7,J,chunksize=8)); s,d=r[:3],r[3:]; pc=lambda a,b:f'{a/max(1,b):.1%}'
            print(f"grouped, told once {n} | one's as two's {pc(s[1],s.sum())}, not known {pc(s[2],s.sum())} | two's as one's {pc(d[0],d.sum())}, not known {pc(d[2],d.sum())} | WRONG {pc(s[1]+d[0],r.sum())} not known {pc(s[2]+d[2],r.sum())}",flush=True)
