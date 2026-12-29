"""Did a program stand still without ending? Every program tells about itself in `diagnostics`, most of them once a second: for each the longest time without
that, in each list, its beginning and end counted too. Counts and times, no word.
usage: python3 -I still.py FOLDER...     (each with lamp/diagnostics.jsonl[.gz] and cut to what the record holds)"""
import sys,gzip,json,glob,os,time,collections
c=lambda t:time.strftime('%H:%M:%S',time.gmtime(t/1000+25200))
W={}; seen=collections.Counter(); span=0; lists=0
for d in sys.argv[1:]:
    T=collections.defaultdict(list)
    for p in glob.glob(d+'/lamp/diagnostics.jsonl*'):
        for L in (gzip.open if p.endswith('gz') else open)(p,'rb'):
            try: h=json.loads(L).get('header')
            except ValueError: continue
            if h: T[h['source']].append(h['at_unix_ms'])
    if not T: print('no diagnostics:',d); continue
    every=sorted(x for v in T.values() for x in v)
    # what was told last before the list is kept for whoever comes later: the list begins behind the last hole of over 20 s in all of them together
    start=every[0]
    for a,b in zip(every,every[1:]):
        if b-a>20000 and b-every[0]<every[-1]-b: start=b
    end=every[-1]; span+=end-start; lists+=1
    for by,v in T.items():
        v=sorted(x for x in v if x>=start); 
        if len(v)<5: continue
        seen[by]+=1; g=max((b-a,a) for a,b in zip([start]+v,v+[end])); s=sorted(b-a for a,b in zip(v,v[1:]))
        if by not in W or g[0]>W[by][0]: W[by]=(*g,s[len(s)//2],os.path.basename(d))
print(f'{lists} lists, {span/60000:.0f} min, {len(W)} programs; the longest time each told nothing about itself, the worst first')
for n,(q,at,h,d) in sorted(W.items(),key=lambda x:-x[1][0]): print(f'  {n:13s} {q/1000:6.1f} s from {c(at)}  (pace {h/1000:.1f} s)  in {seen[n]} lists, {d}')
