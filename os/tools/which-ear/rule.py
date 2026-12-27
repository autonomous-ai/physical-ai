# 0.370's rule by window: a name over 50, surer than talk, music and a laugh in the same second; three at most. Talk/music/laugh are told apart by the world.
import csv,re,sys,collections,numpy as np
src=open(__file__.replace('rule.py','both.py')).read(); exec(src[src.index("RAW={"):src.index("import re")]); S=sys.argv[2].rstrip('/')+'/'
N=open(sys.argv[1]).read().splitlines(); sg=lambda a:1/(1+np.exp(-np.clip(a,-60,60)))
no={67,68,81,103,494,*range(500,521)}; keep=[i for i in range(521) if i not in no]
D=np.load(S+'twenty-b/both.npz'); P=list(csv.DictReader(open(S+'twenty-b/x/played.csv'))); B0=max(float(D['t1']),float(D['t2'])); Z=np.load(S+'twenty-b/ten.npz')
for i,w in((1,'base'),(2,'head')):
    R=[];H=collections.Counter();B=collections.Counter()
    for o in range(10):
        L=sg(Z[f'F{i}_{o}'][:,1024:]); r=x=0
        for p in P:
            if p['kind'] in('music','laughter'): continue
            s,e=float(p['begin_unix_s'])-B0-o*.05,float(p['end_unix_s'])-B0-o*.05; g=set()
            for j in range(len(L)):
                if j*.5+.98>=s+.15 and j*.5<=e+.4:
                    top=sorted(keep,key=lambda k:-L[j,k])[:3]; bar=max(.5,L[j,0],L[j,132],L[j,13]); g|={N[k] for k in top if L[j,k]>bar}
            ok=any(re.search(RAW[p['kind']],y) for y in g); r+=ok; bad=[y for y in g if not re.search(RAW[p['kind']],y)]; x+=bool(bad) and not ok; H[p['kind']+p['n']]+=ok
            for y in bad: B[p['kind']+'>'+y]+=1
        R.append((r,x))
    v=np.array(R); print(w,'of',sum(p['kind'] not in('music','laughter') for p in P),'right',v[:,0].mean(),v[:,0].min(),v[:,0].max(),'| only a wrong name',v[:,1].mean(),{k:c for k,c in H.items() if c},dict(B.most_common(9)))
