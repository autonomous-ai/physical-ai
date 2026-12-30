#!/usr/bin/env python3
"""Taken lines with no other taken line in the two minutes before: was a face there, and did it face the lamp? And how sure is the pair's number, by 2,000 redraws?

    out_of_nowhere.py MARKS.json TAKEN.json FACTS.json WORLD_EVENTS LINE VERDICT"""
import json, os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import pairs, rows
M, P, R = (json.load(open(p)) for p in sys.argv[1:4]); P = {p["line"]: p for p in P}
F = {e.get("ref") for h, b in rows(sys.argv[4]) for e in b.get("entries") or b.get("events") or [b] if e.get("kind") == "faced_line"}
T = {}
for h, b in rows(sys.argv[5]):
    if b.get("final"): T[b["line"]] = h["at_unix_ms"] - (h["at_us"] - b["start_us"]) / 1000
O = {b["line"] for h, b in rows(sys.argv[6]) if (b.get("called") or {}).get("open")}; taken = sorted(T[l] for l in O if l in T)
nowhere = lambda l: not any(0 < T[l] - t < 120000 for t in taken)
near = lambda l: R[l]["it spoke under 20 s before"] or 0
both = lambda l: (l in F) + near(l)
random.seed(1)
for name, ok in (("the judge alone", lambda l: P[l]["why"] == "for_me"), ("all", lambda l: True)):
    yes, no = [l for l in R if ok(l) and M[l][0] not in "SO" and M[l][1] != "w"], [l for l in R if ok(l) and M[l][0] in "SO"]
    for k, f in (("faced", lambda l: float(l in F)), ("spoke", near), ("both", both)):
        a, b = [f(l) for l in yes], [f(l) for l in no]; r = sorted(pairs(random.choices(a, k=len(a)), random.choices(b, k=len(b))) for _ in range(2000)); print(f"{name}: {k} {pairs(a, b)} ({r[100]}-{r[1899]})")
    for side, s in (("for it", yes), ("not", no)):
        n = [l for l in s if nowhere(l)]; v = lambda k: [R[l][k] for l in n]
        print(f"  out of nowhere, {side}: {len(n)}; a face seen at some moment {sum((x or 0) > 0 for x in v('a face in view'))}, more than half of it {sum((x or 0) > .5 for x in v('a face in view'))}; faced {sum(l in F for l in n)}; speaking face known {sum(x == 1 for x in v('the speaking face is known'))}, turned to it {sum((x or 0) > .5 for x in v('the speaking face faces it'))}")
