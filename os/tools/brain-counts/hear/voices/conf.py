from today import *
import datetime
v=np.array([r['voice'] for r in R]); V=sorted(set(v)); q=np.array([r['loud'] for r in R]); ok=q>55; U=lambda x:x/np.linalg.norm(x)
mu={a:U(P[(v==a)&ok].mean(0)) for a in V}; near=np.array([V[int(np.argmax([p@mu[a] for a in V]))] for p in P])
print('loud lines',ok.sum()); 
for a in V: print(a,collections.Counter(near[(v==a)&ok]).most_common(4),'quiet',(~ok&(v==a)).sum())
day=lambda i:datetime.datetime.fromtimestamp(R[i]['start']/1e6).strftime('%d %Hh') if R[i]['start']>1e15 else R[i]['dir'][:14]
by=collections.defaultdict(collections.Counter)
for i in np.where(ok)[0]: by[(R[i]['dir'].split('/')[0][:4])][(v[i]==near[i])]+=1
print({k:(c[True],c[False]) for k,c in by.items()})
runs=collections.defaultdict(collections.Counter)
for i in np.where(ok&(v!=near))[0]: runs[R[i]['run']][(str(v[i]),str(near[i]))]+=1
for k,c in sorted(runs.items(),key=lambda z:-sum(z[1].values()))[:14]: print(k,c.most_common(4),'of',sum(1 for r in R if r['run']==k))
