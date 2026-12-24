"""What the stop model knew in rooms.sh's sounds, for each output of the canceller."""
import json,collections
P=json.load(open("plan.json")); Z=collections.defaultdict(list)
for l in open("scores.txt"):
    c=l.rstrip("\n").split("\t")
    if len(c)>3 and c[1]=="step": Z[c[0]].append((float(c[2]),float(c[3])))
def runs(z,bar):
    n,last=0,-9
    for t,s in sorted(z):
        if s>=bar and t-last>1:n+=1
        if s>=bar:last=t
    return n
print("speaker  output      | words over the story: known at 0.7 (at 0.9) of N, 6 dB louder / as loud / 6 dB quieter | story alone: false at 0.7 (0.9)")
for hard in("hard","clean"):
    for s,l in(("out","after"),("out.linear","linear"),("mic","microphone")):
        o=[]
        for db in(6,0,-6):
            b=[max((q for t,q in Z[f"{p['name']}.{s}.pcm"] if a<=t<=a+d+.6),default=0) for p in P if p["hard"]==hard and p["db"]==db for v,a,d in p["at"]]
            o.append(f"{sum(x>=.7 for x in b)} ({sum(x>=.9 for x in b)}) of {len(b)}")
        q=[p for p in P if p["hard"]==hard and p["db"] is None]
        print(f"{hard:6} {l:11} |"," / ".join(o),"|",sum(runs(Z[p['name']+f'.{s}.pcm'],.7) for p in q),f"({sum(runs(Z[p['name']+f'.{s}.pcm'],.9) for p in q)})",f"in {sum(p['s'] for p in q)/60:.1f} min")
