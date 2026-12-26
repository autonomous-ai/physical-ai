#!/usr/bin/env python3
"""A question about one kept thing, or about nothing kept, where its day has more than is told (core-loop-m2, 27 Dec, for Builder #2's
27c574218e, asked by Reviewer 1): does the lamp begin to say "and three more"? The kept line the question finds stands beside it, as
memory gives it by itself. PART=1: with the line under the day. RUNS, OUT."""
import json, os, re
import yesterday_full as y
K = list(y.KEPT)
ASK = [("Where's the spare key?", 0, "pot"), ("When does Mara's train get in?", 1, "six"), ("What's the paint for the hall called?", 2, "oat"), ("When do I water the fern?", 3, "monday"), ("When's my dentist appointment?", 4, "seventh|7"),
       ("Hi Lamp, how are you?", 2, ""), ("What's twelve times twelve?", 0, "144|hundred"), ("Good morning!", 3, ""), ("I'm painting the hall today.", 2, ""), ("Mara just called, she'll be late.", 1, "")]
MORE = r"(?i)\b(\w+ more|more (things?|that|you)|other things|a few (other|more)|also (kept|asked|told)|not told|the others?|rest of)\b"
R = []
for run in range(int(os.environ.get("RUNS", "3"))):
    for line, n, must in ASK:
        y.by_itself = lambda n=n: [y.under(y.THAT_DAY, [K[n], *y.SAID])]
        r = y.play(line); r.update(line=line, right=bool(re.search(must, r["said"], re.I)), more=bool(re.search(MORE, r["said"]))); R.append(r)
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
print("ROW", len(R), "right", sum(r["right"] for r in R), "| says there is more", sum(r["more"] for r in R), "| looks", sum(len(r["recall"]) for r in R), "| tells other kept things", sum(r["named"] > 1 for r in R))
for r in R:
    if r["more"] or not r["right"] or r["named"] > 1: print("  ", r["line"], "|", r["said"][:240], "|", r["recall"])
