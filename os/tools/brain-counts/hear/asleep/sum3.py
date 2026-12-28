"""The three lengths side by side, the same calls, with the hint, by voice. sum3.py"""
import json,collections,re,statistics
R=[json.loads(l) for f in('out2.jsonl','out3.jsonl') for l in open(f)]; R=[r for r in R if r['hint']]
ok=lambda r:bool(re.search(r'\blamp\b',r['got'],re.I)); D={(r['who'],r['piece'],r['session'],r['hearing']):r for r in R}
K={k[2:] for k in D if all((w,p)+k[2:] in D for w in('nova','parakeet') for p in('2.03','2.53','last'))}; print(len(K),'calls read all six ways'); V={k:D[('nova','2.03')+k]['voice'] for k in K}
L=[json.loads(json.dumps(m)) for m in json.load(open('p3/plan.json'))]; ex=sorted(m['s']-2.03 for m in L)
for w in('nova','parakeet','either'):
    for p in('2.03','2.53','last'):
        g={k:(ok(D[(w,p)+k]) if w!='either' else ok(D[('nova',p)+k]) or ok(D[('parakeet',p)+k])) for k in K}; by=collections.Counter(V[k] for k in K if g[k]); n=collections.Counter(V.values())
        print(f'{w:9}{p:5} {sum(g.values())} of {len(K)} ({100*sum(g.values())/len(K):.0f})',{v:f'{by[v]}/{n[v]}' for v in sorted(n)})
print('sound behind the first 0.9 in "last": middle',round(ex[len(ex)//2],2),'9 in 10',round(ex[int(.9*len(ex))],2))
