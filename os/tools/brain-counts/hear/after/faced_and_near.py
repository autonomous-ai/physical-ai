#!/usr/bin/env python3
"""The lamp's own `faced_line` ("someone was turned to me as it was said") and "it had spoken under 20 s before", alone and together: of the taken lines, at how many for it and at how many not?

    faced_and_near.py MARKS.json TAKEN.json FACTS.json WORLD_EVENTS(.gz)      # FACTS as who_was_it_for.py wrote them"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import pairs, rows
M, P, R = (json.load(open(p)) for p in sys.argv[1:4]); P = {p["line"]: p for p in P}
F = {e.get("ref") for h, b in rows(sys.argv[4]) for e in b.get("entries") or b.get("events") or [b] if e.get("kind") == "faced_line"}
near = lambda l: R[l]["it spoke under 20 s before"] or 0
for name, ok in (("the judge alone", lambda l: P[l]["why"] == "for_me"), ("all", lambda l: True)):
    yes, no = [l for l in R if ok(l) and M[l][0] not in "SO" and M[l][1] != "w"], [l for l in R if ok(l) and M[l][0] in "SO"]
    for k, f in (("faced", lambda l: float(l in F)), ("it had just spoken", near), ("both", lambda l: float(l in F and near(l) == 1)), ("neither", lambda l: float(l not in F and near(l) == 0)), ("counted together", lambda l: (l in F) + near(l))):
        print(f"{name:16} {k:20} {sum(f(l) > 0 for l in yes)} of {len(yes)} for it, {sum(f(l) > 0 for l in no)} of {len(no)} not, of 100 pairs {pairs([f(l) for l in yes], [f(l) for l in no])}")
