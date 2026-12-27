"""Told wrongly (one person's lines as two's, or two's as one's), not known, right. A line that fits no other is nobody yet."""
from few import *
def r5(a):
    t,k,way=a; r=np.zeros(6,int); N=[]
    if way=='today': m=Today(64); N=[m.number(P[i]) or 0 for i in t]
    for x in range(1,len(t)):
        if way=='today': g,me=N[max(0,x-10):x],N[x]; alone=set()
        else:
            h=t[max(0,x-63):x+1]; o=grpa(P[h],k,np.log(.25)); c=collections.Counter(o.tolist()); o=[0 if way=='nobody yet' and c[i]==1 else i for i in o.tolist()]; g,me=o[-1-min(10,x):-1],o[-1]
        for y,gy in zip(t[max(0,x-10):x],g): r[(0 if v[y]==v[t[x]] else 3)+(2 if not me or not gy else 0 if gy==me else 1)]+=1
    return r
if __name__=='__main__':
    J={}
    for n in(1,2,3,6):
        J[n]=[]
        for test in itertools.combinations(VS,n):
            k=learn3([x for x in VS if x not in test] if n<6 else VS); J[n]+=[(t,k) for t in (ch1(test[0]) if n==1 else chunks(test))]
    with ProcessPoolExecutor(10) as e:
        for way in('today','grouped','nobody yet'):
            for n in J:
                r=sum(e.map(r5,[(t,k,way) for t,k in J[n]],chunksize=8)); s,d=r[:3],r[3:]; pc=lambda a,b:f'{a/max(1,b):.1%}'
                print(f"{way:11s} {n} people | one person's lines: same {pc(s[0],s.sum())} ANOTHER {pc(s[1],s.sum())} not known {pc(s[2],s.sum())} | two people's: another {pc(d[1],d.sum())} THE SAME {pc(d[0],d.sum())} not known {pc(d[2],d.sum())} | told wrongly {pc(s[1]+d[0],r.sum())} not known {pc(s[2]+d[2],r.sum())}",flush=True)
