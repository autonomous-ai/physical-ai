#!/usr/bin/env python3
"""While somebody talks on without a pause, how often does `hearing/line` get new words, and when is it said for whom they are? Numbers alone.
    words_while_talking.py DAY_FOLDER OURS.json"""
import sys,os,glob,json,collections,bisect,statistics as st
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from who_was_it_for import rows
F=sys.argv[1]
def R(t): f=glob.glob(f"{F}/{t}.jsonl")+glob.glob(f"{F}/{t}.jsonl.gz"); return rows(f[0]) if f else []
T=collections.defaultdict(list); L=collections.defaultdict(list); P=collections.defaultdict(list)
for h,b in R("hearing_turn"): T[b.get("line")].append((h["at_us"]/1e6,b["state"]))
for h,b in R("hearing_line"): L[b["line"]].append((h["at_us"]/1e6,len((b.get("words") or "").split()),bool(b.get("final"))))
for h,b in R("call_pause"):
    if b.get("to_others") is not None: P[b["line"]].append((h["at_us"]/1e6,b["to_others"]))
g=collections.defaultdict(list); first=[]; oth=[]; n=0; where=collections.Counter()
for l,t in T.items():
    if not l: continue
    t=sorted(t); runs=[]; on=None
    for at,s in t:
        if s in("speaking","resumed"): on=at if on is None else on
        elif on is not None: runs.append((on,at)); on=None
    for a,z in runs:
        if z-a<3: continue
        n+=1; w=[]; last=max([k for at,k,f in L[l] if at<a],default=0)
        for at,k,f in sorted(L[l]):
            if a<=at<z and k!=last: w.append(at); last=k
        g["new words in it"].append(len(w)); g["seconds"].append(z-a)
        if len(w)>1: g["between two"]+= [y-x for x,y in zip(w,w[1:])]
        if w: first.append(w[0]-a)
        g["last words before its pause, s"].append(z-(w[-1] if w else a))
    for at,o in P[l]:
        if not o: continue
        s=[x for a,x in t if a<=at]; where["said to others, as they "+("talk" if s and s[-1] in("speaking","resumed") else "pause" if s and s[-1]=="pausing" else "are done")]+=1
m=lambda x:f"{st.median(x):.1f}" if x else "-"
print(f"stretches of 3 s and more without a pause: {n}, {m(g['seconds'])} s in the middle | new words told in one: {m(g['new words in it'])} (none in {sum(x==0 for x in g['new words in it'])}) | the first after {m(first)} s | between two {m(g['between two'])} s | nothing new for the last {m(g['last words before its pause, s'])} s of it")
print(dict(where))
