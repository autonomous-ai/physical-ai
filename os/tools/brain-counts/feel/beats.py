"""beats.py DIR...: how often the ring beats after each feeling, from its film."""
import json,sys,bisect
for p in sys.argv[1:]:
    F=[json.loads(l) for l in open(p+'/ring-film.jsonl') if l.endswith('}\n')]; T=[f['at_unix_ms']/1e3 for f in F]
    def lum(t):
        h=F[max(0,bisect.bisect_right(T,t)-1)]['pixels']; return sum(int(h[i:i+2],16) for i in range(0,192,2))/96
    print(p[-9:])
    for k,t,rc,_ in json.load(open(p+'/times.json')):
        if k=='calm': continue
        x=[lum(t+i*.05) for i in range(280)]; y=x[160:]; lo=hi=y[0]; up=False; n=0; m=(max(y)-min(y))*.4
        if max(y)-min(y)>=1:
            for v in y:
                lo=min(lo,v);hi=max(hi,v)
                if not up and v-lo>m: up=True;hi=v;n+=1
                elif up and hi-v>m: up=False;lo=v
        print(f'  {k:9} beats 8-14 s: {n:2}  range {min(y):.1f}-{max(y):.1f}')
