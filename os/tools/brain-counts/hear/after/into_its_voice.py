#!/usr/bin/env python3
"""Calls by name (awake) said while the lamp was speaking itself, beside those said into its silence: noticed at once, late or never (how_soon_there.py)?

    into_its_voice.py [-v] RUN…     # its voice: `speaker/played` with `of` and a level over 0.001, in the 1 s before "Hey" up to 1.5 s behind it. Counts and case names alone."""
import collections, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gzip, json
from how_soon_there import one, find, LAMP
from lines import messages
T = {k: collections.Counter() for k in ("into its voice", "into its silence")}; V = []
for r in [x for x in sys.argv[1:] if x != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n))
    S = [(s["from"], s["to"], c["id"]) for c in map(json.loads, filter(str.strip, gzip.open(p, "rt") if p.endswith("gz") else open(p))) for s in c.get("said") or [] if s.get("from") and LAMP.search(s["words"]) and s["words"].lower().startswith("hey")]
    try: O = one(d)
    except (Exception, SystemExit) as e: print(os.path.basename(d), "not read:", type(e).__name__); continue
    on = [at for at, t, b in messages(find(d), ("speaker/played",)) if b.get("of") and (b.get("level") or 0) > .001]
    assert len(S) == len(O), (len(S), len(O))
    for (a, z, i), o in zip(S, O):
        if o[1] in ("asleep", "line called before"): continue
        k = "into its voice" if any(a - 1000 <= t <= a + 1500 for t in on) else "into its silence"; T[k][o[1]] += 1
        if k == "into its voice" and o[1] != "at once": V.append((os.path.basename(d), i, o[1]) + ((round(o[3][0] / 1000, 1), o[3][1]) if o[3] else ()))
for k, c in T.items(): print(f"{k:18} {sum(c.values()):4} | at once {c['at once']} | late {c['late']} | never {c['never']}")
if "-v" in sys.argv: [print("    ", *v) for v in V]
# the ear for its name beside it, sure at 0.9: best `name/heard` from "Hey" to 2.5 s behind it
R = collections.defaultdict(collections.Counter)
for r in [x for x in sys.argv[1:] if x != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n)); O = []
    S = [(s["from"], s["to"], c["id"]) for c in map(json.loads, filter(str.strip, gzip.open(p, "rt") if p.endswith("gz") else open(p))) for s in c.get("said") or [] if s.get("from") and LAMP.search(s["words"]) and s["words"].lower().startswith("hey")]
    try: O = one(d)
    except (Exception, SystemExit): continue
    M = list(messages(find(d), ("speaker/played", "name/heard"))); on = [at for at, t, b in M if t == "speaker/played" and b.get("of") and (b.get("level") or 0) > .001]; H = [(at, b.get("score") or 0) for at, t, b in M if t == "name/heard"]
    for (a, z, i), o in zip(S, O):
        if o[1] in ("asleep", "line called before"): continue
        e = max([s for t, s in H if a - 200 <= t <= a + 2500] or [0]); R["into its voice" if any(a - 1000 <= t <= a + 1500 for t in on) else "into its silence"]["sure" if e >= .9 else "0.5 to 0.9" if e >= .5 else "nothing"] += 1
print("the ear for its name:", {k: dict(v) for k, v in R.items()})
