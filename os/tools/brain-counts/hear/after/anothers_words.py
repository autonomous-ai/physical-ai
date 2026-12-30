#!/usr/bin/env python3
"""A played list: the lines whose words neither our Mac played nor our lamp said, by hand after. anothers_words.py [-v] RUN…"""
import gzip, json, os, re, sys, collections
T = lambda s: re.findall(r"[a-z0-9']+", s.lower())
for r in [a for a in sys.argv[1:] if a != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n)); n = other = 0; cases = set(); W = {}; near = {}; C = [json.loads(l) for l in (gzip.open if p.endswith("gz") else open)(p, "rt")]
    pl = collections.Counter(); lamp = set()
    for c in C:
        for s in c["said"]: pl.update(set(T(s["words"])))
        for e in c["events"]:
            b = e["b"]
            if e["t"] == "voice/line": lamp |= set(T(b.get("text") or ""))
            if e["t"] == "hearing/line" and b.get("words") and b.get("final"): W[b["line"]] = b["words"]; near.setdefault(b["line"], (c["id"], e["at"], c["said"]))
    for l, w in W.items():
        t = T(w); n += 1; alien = [x for x in t if x not in pl and x not in lamp and len(x) > 2]
        if len(alien) >= 2:
            other += 1; cases.add(near[l][0])
            if "-v" in sys.argv: print("  ", near[l][0], round((near[l][1] - max([s["to"] for s in near[l][2] if s["to"] < near[l][1]] or [near[l][1]])) / 1000, 1), "s behind our last |", w[:120])
    print(os.path.basename(d), "lines with words", n, "| two and more of nobody's", other, "| in cases", len(cases), "of", len(C))
