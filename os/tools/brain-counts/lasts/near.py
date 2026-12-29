"""How long the talk's questions waited for the answer's head, over lists, from pai-mind's journal. Counts and milliseconds, no word.
usage: python3 -I near.py FOLDER..."""
import sys,gzip,re,collections
A=re.compile(r'^\w+ +\d+ (\d\d):(\d\d):(\d\d)\S* .*pai-mind\[\d+\]: pai-mind: an ask: ([^,]+),.*headers at (\d+) ms')
N=re.compile(r"pai-mind\[\d+\]: .*(the relay's nearer server failed) \(([^)]*)\)")
tot=collections.defaultdict(list)
for f in sys.argv[1:]:
    h=[];g=collections.Counter();T=None
    for L in gzip.open(f+'/journal.txt.gz','rt',errors='replace'):
        m=A.match(L)
        if m: h.append((m[4],int(m[5]))); tot[m[4]].append(int(m[5]))
        m=N.search(L)
        if m: g[m[2]]+=1; T=L[7:15]
    x=sorted(b for a,b in h); q=lambda p:x[int(p*(len(x)-1))]
    print(f"{f.strip('/')[8:]:14} asks {len(x):4} head ms: middle {q(.5)}, 90 {q(.9)}, over 4 s {sum(b>4000 for b in x)}, over 8 s {sum(b>8000 for b in x)}; given up {dict(g)} {T or ''}")
print()
for k,x in sorted(tot.items(),key=lambda e:-len(e[1]))[:14]:
    x.sort(); print(f"{k[:44]:44} {len(x):4} middle {x[len(x)//2]:5} 90 {x[int(.9*(len(x)-1))]:5} over 4 s {sum(b>4000 for b in x)}")
