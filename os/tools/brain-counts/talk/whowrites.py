"""Who really wrote each topic in recorded runs, by the name in each message. usage: whowrites.py RUN…"""
import sys,re,collections
P=collections.defaultdict(collections.Counter)
rx=re.compile(r'^\{"t": ?"([^"]+)", ?"at": ?[\d.]+, ?"by": ?"([^"]*)"')
for R in sys.argv[1:]:
    for l in open(R+'/bus.jsonl',errors='replace'):
        m=rx.match(l[:300])
        if m: P[m.group(1)][re.sub(r'\.\d+.*$','',m.group(2))]+=1
for t in sorted(P): print(t,dict(P[t].most_common(9)))
