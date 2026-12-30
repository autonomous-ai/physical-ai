#!/usr/bin/env python3
"""Lost calls by name (awake): how many had at least a weak sign by the ear for the name, so that its piece could be read once more by itself? The most a mend of that second reading can win, never what it will.

    second_chance.py [-v] RUN…     # lost: no line said while or right behind the call was settled as called (strict_calls.py's way, with cut-out questions); weak sign: the best `name/heard` from "Hey" to 2.5 s behind it. Counts and case names."""
import collections, gzip, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from how_soon_there import find
from lines import messages
ALL = collections.Counter()
for r in [x for x in sys.argv[1:] if x != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next((d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n)), None)
    if not p: print(os.path.basename(d), "no cases"); continue
    C = [json.loads(l) for l in (gzip.open if p.endswith("gz") else open)(p, "rt") if l.strip()]
    S = sorted((s["from"], s["to"], c["id"]) for c in C for s in c["said"] if s.get("from") and re.match(r"(hey|hi|hello)\W+lamp\b", s["words"].strip(), re.I))
    G, H, V, L = [], [], {}, {}
    for a, t, b in messages(find(d), ("gate/senses", "name/heard", "call/verdict", "hearing/line")):
        if t == "gate/senses": G.append((a, bool(b.get("open"))))
        elif t == "name/heard": H.append((a, b.get("score") or 0))
        elif t == "hearing/line": x = L.setdefault(b["line"], [a, a]); x[1] = a
        elif b.get("settled"): V[b["line"]] = (a, bool((b.get("called") or {}).get("open")))
    N = collections.Counter(); out = []
    for n, (a, z, i) in enumerate(S):
        g = [o for t, o in G if t <= a]
        if g and not g[-1]: continue
        nxt = S[n + 1][0] if n + 1 < len(S) else z + 40000; N["calls"] += 1
        if any(o and l in L and L[l][0] <= min(nxt, z + 15000) and L[l][1] >= a and t < max(nxt, z + 15000) for l, (t, o) in V.items()): continue
        e = max([s for t, s in H if a - 200 <= t <= a + 2500] or [0]); k = "sure, 0.9" if e >= .9 else "weak sign" if e >= .5 else "nothing"; N["lost"] += 1; N[k] += 1; out.append((i, round(e, 2)))
    ALL += N; print(f"{os.path.basename(d):24} calls {N['calls']:3} | lost {N['lost']:2} | the ear: sure {N['sure, 0.9']}, a weak sign {N['weak sign']}, nothing {N['nothing']}", out if "-v" in sys.argv else "")
print("TOGETHER", dict(ALL))
