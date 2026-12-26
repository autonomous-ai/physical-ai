#!/usr/bin/env python3
"""What the talk's first word is made of: early answers used and thrown away, and why.

    headstart.py FROM_HH:MM:SS JOURNAL.gz...

JOURNAL is `journalctl -o short-precise`, gzipped. It prints times and counts, never a word."""
import gzip,re,collections,sys
seen=set(); M={}; R={}; beside={}; thrown=collections.defaultdict(list)
for f in sys.argv[2:]:
    for l in gzip.open(f,"rt"):
        if l in seen or "pai-mind[" not in l or not sys.argv[1]<=l[7:15]: continue
        seen.add(l); m=re.search(r"-(line-\d+)[:, ]",l); k=m and m[1]
        if not k: continue
        if "whole; first words" in l:
            a=re.search(r"first words (\d+) ms",l); 
            if not a: continue
            mo=[(int(a1),int(b) if b else None,int(c) if c else None) for a1,b,c in re.findall(r"model \d+: asked at (\d+) ms(?:, begun at (\d+) ms)?(?:, done at (\d+) ms)?",l)]
            M[k]=(int(a[1]),0,mo)
        elif "reads for" in l: R[k]={a:int(b) for a,b in re.findall(r"(world|time|memory|settings|own lines) (\d+) ms",l)}
        elif "begun beside the question," in l: beside[k]=int(re.search(r"(\d+) ms ago",l)[1])
        elif "thrown away:" in l: thrown[k].append(l.rsplit(":",1)[1].strip())
q=lambda x,p:sorted(x)[min(len(x)-1,int(p*len(x)))] if x else None
def show(n,ks):
    w=[M[k][0] for k in ks]; print(f"{n:52} {len(ks):4} first words: middle {q(w,.5)} 90: {q(w,.9)}")
print("answers",len(M)); hs=[k for k in M if k in beside]; no=[k for k in M if k not in beside]
show("head start used",hs); show("no head start",no)
show("  begun, and thrown away for this line",[k for k in no if thrown.get(k)]); print("     why",collections.Counter(x for k in no for x in thrown.get(k,[])))
show("  never begun, or not said",[k for k in no if not thrown.get(k)])
for n in(0,1,2,3): show(f"no head start, {n} model round(s)",[k for k in no if len(M[k][2])==n])
P1=[M[k][2] for k in no if len(M[k][2])==1]; P2=[M[k][2] for k in no if len(M[k][2])==2]
print("one round: until asked",q([p[0][0] for p in P1],.5),"| asked -> first piece",q([p[0][1]-p[0][0] for p in P1 if p[0][1]],.5))
print("two rounds: 1st asked -> done",q([p[0][2]-p[0][0] for p in P2 if p[0][2]],.5),"| 1st done -> 2nd asked",q([p[1][0]-p[0][2] for p in P2 if p[0][2]],.5),"| 2nd asked -> piece",q([p[1][1]-p[1][0] for p in P2 if p[1][1]],.5))
me=[r["memory"] for r in R.values() if "memory" in r]; print("memory read ms: middle",q(me,.5),"90",q(me,.9),"longest",max(me) if me else None)
print("all head starts thrown away",collections.Counter(x for v in thrown.values() for x in v))
