#!/usr/bin/env python3
"""A day's answers to people: how many came in pieces (a hole: 0.7 s of silence and more), and what was said in the holes?

    pieces_by_day.py MARKS.json OURS.json LINE TURN VERDICT PLAYED VOICE_LINE      # OURS as played_by_us.py wrote it; answers to our own plays are left out. Numbers alone."""
import bisect, collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
a = sys.argv; M, OURS = json.load(open(a[1])), json.load(open(a[2]))
L = {b["line"]: (b["start_us"] / 1e6, h["at_us"] / 1e6, (b.get("words") or "").strip()) for h, b in rows(a[3]) if b.get("final")}
T = sorted(((h["at_us"] / 1e6, b.get("line"), b.get("state")) for h, b in rows(a[4])), key=lambda x: x[0]); TT = [x[0] for x in T]
V = {b["line"]: b for h, b in rows(a[5]) if b.get("line")}
bits = {}
for h, b in rows(a[6]):
    if (b.get("level") or 0) > .001 and b.get("of"):
        t = h["at_us"] / 1e6; q = bits.setdefault(b["of"], [])
        if q and t - q[-1][1] < .7: q[-1][1] = t
        else: q.append([t, t])
N, W, H = collections.Counter(), collections.Counter(), collections.defaultdict(list)
for h, b in rows(a[7]):
    q, l = bits.get(b.get("ask")), b.get("answers")
    if b.get("source") != "reply" or not q or l not in L or OURS.get(l, "nobody") != "nobody": continue
    side = "for it" if l in M and M[l][0] not in "SO" else "asked nothing" if l in M else "not marked"
    N[(side, "in pieces" if len(q) > 1 else "whole")] += 1
    for x, y in ((p[1], r[0]) for p, r in zip(q, q[1:])):
        said = {t[1] for t in T[bisect.bisect(TT, x - .3):bisect.bisect(TT, y)] if t[1] and t[2] != "ended"}
        k = ("no line at all" if not said else "the caller's own line" if said == {l} else "a line with words, taken as called" if any((V.get(s, {}).get("called") or {}).get("open") and s != l for s in said)
             else "a line with words, let go" if any(L.get(s, (0, 0, ""))[2] for s in said) else "a sound without words")
        W[k] += 1; H[k].append(y - x)
for s in ("for it", "asked nothing", "not marked"): print(f"{s}: {N[(s, 'in pieces')]} of {N[(s, 'in pieces')] + N[(s, 'whole')]} in pieces")
for k, n in W.most_common(): print(f"  {n:3} holes · {k} · {st.median(H[k]):.1f} s in the middle, longest {max(H[k]):.1f}")
