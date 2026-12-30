#!/usr/bin/env python3
"""The one who speaks, turned to the lamp: by the head (`facing`) or as the lamp's programs have it (`turned_to_lamp`: the gaze where it was read, else the head)? On the marked lines, and how often the two differ over the day.

    head_or_gaze.py MARKS.json FACTS.json LINE FACES"""
import bisect, collections, json, os, random, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import pairs, rows
a = sys.argv; M, R = (json.load(open(p)) for p in a[1:3]); U, L = {}, {}
for h, b in rows(a[3]):
    if b.get("until_us"): U[b["line"]] = b["until_us"]
    if b.get("final"): L[b["line"]] = (h["at_unix_ms"], h["at_us"], b)
F = sorted(((h["at_unix_ms"] - (b.get("age_ms") or 0), b.get("faces") or []) for h, b in rows(a[4])), key=lambda x: x[0]); T = [x[0] for x in F]
C = collections.Counter(); G = collections.Counter(); X = {}
for _, faces in F:
    for f in faces:
        if f.get("looking") is not None: G["gaze read"] += 1; G["gaze yes"] += f["looking"]; G["head to it, gaze no"] += bool(f.get("facing")) and not f["looking"]; G["head to it"] += bool(f.get("facing"))
for l, (ms, us, b) in L.items():
    if not (b.get("words") or "").strip(): continue
    s, e = ms - (us - b["start_us"]) / 1000 - 200, ms - (us - U.get(l, us)) / 1000 + 200
    some = [f for _, x in F[bisect.bisect(T, s):bisect.bisect(T, e)] for f in x]; yes = collections.Counter(f["id"] for f in some if (f.get("speaking") or {}).get("state") == "yes")
    if not yes: continue
    mine = [f for f in some if f["id"] == yes.most_common(1)[0][0]]; head = [f["facing"] for f in mine if f.get("facing") is not None]
    if not head: continue
    prog = [f["facing"] if f.get("looking") is None else f["looking"] for f in mine if f.get("facing") is not None or f.get("looking") is not None]
    X[l] = (st.mean(head), st.mean(prog)); C[("head to it" if X[l][0] > .5 else "head away", "program: to it" if X[l][1] > .5 else "program: away")] += 1
print(dict(G)); [print(n, k) for k, n in C.most_common()]
yes, no = [l for l in R if l in X and M[l][0] not in "SO" and M[l][1] != "w"], [l for l in R if l in X and M[l][0] in "SO"]; random.seed(1)
for n, i in (("by the head", 0), ("as the programs have it", 1)):
    A, B = [X[l][i] for l in yes], [X[l][i] for l in no]; r = sorted(pairs(random.choices(A, k=len(A)), random.choices(B, k=len(B))) for _ in range(2000)); print(n, len(A), len(B), "over half", sum(x > .5 for x in A), sum(x > .5 for x in B), "of 100 pairs", pairs(A, B), r[100], r[1899])
