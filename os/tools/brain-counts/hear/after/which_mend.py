#!/usr/bin/env python3
"""Lost calls by name, awake, where the ear for the name had a sign (0.5 and more; `second_chance.py`): which of the two mends of the name's second reading opens it?

    which_mend.py [-v] RUN…      # the reader (a talk open, first sign within 0.5 s of the line's begin), the "Hey" (first sign later than 0.5 s), both, neither. Lines and signs matched as in Hearing's `named_too_late.py`. Beside it: in how many the line was over before the last sign came, as `reads_a_name` waits for that one and wants the line open. Counts and case names, no words."""
import collections, gzip, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from how_soon_there import find
from lines import messages
def bus(d):
    p = next((d + n for n in ("/bus.jsonl", "/bus.jsonl.gz") if os.path.exists(d + n)), None)
    if not p: return
    for l in (gzip.open if p.endswith("gz") else open)(p, "rt", errors="replace"):
        if '"world/state"' in l and '"conversation_open"' in l:
            try: e = json.loads(l)
            except ValueError: continue
            if e["t"] == "world/state": yield e["at"], e["b"].get("conversation_open")
ALL = collections.Counter()
for r in [x for x in sys.argv[1:] if x != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n))
    C = [json.loads(l) for l in (gzip.open if p.endswith("gz") else open)(p, "rt") if l.strip()]
    S = sorted((s["from"], s["to"], c["id"]) for c in C for s in c["said"] if s.get("from") and re.match(r"(hey|hi|hello)\W+lamp\b", s["words"].strip(), re.I))
    G, Q, V, L, T = [], {}, {}, {}, list(bus(d))
    for a, t, b in messages(find(d), ("gate/senses", "name/heard", "call/verdict", "hearing/line")):
        if t == "gate/senses": G.append((a, bool(b.get("open"))))
        elif t == "name/heard":
            if (b.get("score") or 0) >= .5 and b.get("hearing"):
                h = Q.setdefault(b["hearing"], [a, a, 0, b["hearing"]]); h[1] = a; h[2] = max(h[2], b["score"])   # first told, last told, best
        elif t == "hearing/line": x = L.setdefault(b["line"], [a, a, b.get("start_us"), None]); x[1] = a; x[3] = x[3] or (a if b.get("final") else None)
        elif b.get("settled"): V[b["line"]] = (a, bool((b.get("called") or {}).get("open")))
    N = collections.Counter(); out = []
    for n, (a, z, i) in enumerate(S):
        g = [o for t, o in G if t <= a]
        if g and not g[-1]: continue
        nxt = S[n + 1][0] if n + 1 < len(S) else z + 40000; lim = min(nxt, z + 15000)
        if any(o and l in L and L[l][0] <= lim and L[l][1] >= a and t < max(nxt, z + 15000) for l, (t, o) in V.items()): continue
        N["lost"] += 1; near = [h for h in Q.values() if a - 200 <= h[0] <= a + 2500]
        if not near: N["no sign"] += 1; continue
        _, at, sc, us = near[0]; fits = [us - x[2] for x in L.values() if x[2] and x[0] <= lim and x[1] >= a and -1500000 <= us - x[2]]
        talk = ([o for t, o in T if t <= at] or [None])[-1]
        if not fits: k = "no line by it"
        else:
            b = min(fits) / 1e6; k = ("a line that ran on" if b > 1 else "both" if b > .5 and talk else "the Hey" if b > .5 else "the reader" if talk else "talk not told" if talk is None else "neither")
        # the reading asks for an open line: how long was it still open as the last sign came (ms; below 0: over already)?
        own = min((x for x in L.values() if x[2] and x[0] <= lim and x[1] >= a and -1500000 <= us - x[2]), key=lambda x: us - x[2], default=None); left = own[3] - at if own and own[3] else None
        N[k] += 1; N["over before the last sign"] += left is not None and left < 0; out.append((i, round(sc, 2), k, round(min(fits) / 1e6, 2) if fits else None, talk, left))
    ALL += N; print(f"{os.path.basename(d):22}", dict(N), out if "-v" in sys.argv else "")
print("TOGETHER", dict(ALL))
