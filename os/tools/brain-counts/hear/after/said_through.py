#!/usr/bin/env python3
"""Of a day's answers to people: said through, in pieces (0.7 s of silence and more, then on), or broken off; and what was heard where it stood still or broke off?
    said_through.py OURS.json LINE TURN VERDICT PLAYED VOICE_LINE     OURS: as played_by_us.py wrote it; answers to our own plays are left out. Numbers alone."""
import bisect, collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
a = sys.argv; OURS = json.load(open(a[1]))
L = {b["line"]: (b["start_us"] / 1e6, h["at_us"] / 1e6, (b.get("words") or "").strip()) for h, b in rows(a[2]) if b.get("final")}
T = sorted(((h["at_us"] / 1e6, b.get("line"), b.get("state")) for h, b in rows(a[3])), key=lambda x: x[0]); TT = [x[0] for x in T]
V, STOP = {}, []
for h, b in rows(a[4]):
    if b.get("line"): V[b["line"]] = b
    if b.get("kind") in ("stop", "pause") or (b.get("called") or {}).get("kind") in ("stop", "pause"): STOP.append(h["at_us"] / 1e6)
bits = {}
for h, b in rows(a[5]):
    if (b.get("level") or 0) > .001 and b.get("of"):
        t = h["at_us"] / 1e6; q = bits.setdefault(b["of"], [])
        if q and t - q[-1][1] < .7: q[-1][1] = t
        else: q.append([t, t])
def heard(x, y, own):
    said = {t[1] for t in T[bisect.bisect(TT, x - .3):bisect.bisect(TT, y)] if t[1] and t[2] != "ended"}
    if any(x - .5 <= s <= y + .5 for s in STOP): return "a stop or wait"
    if not said: return "no line at all"
    if said == {own}: return "the caller's own line"
    if any((V.get(s, {}).get("called") or {}).get("open") and s != own for s in said): return "a line with words, taken as for it"
    return "a line with words, let go" if any(L.get(s, (0, 0, ""))[2] for s in said) else "a sound without words"
N, W, H, K = collections.Counter(), collections.defaultdict(collections.Counter), [], collections.Counter()
for h, b in rows(a[6]):
    K[(b.get("source"), bool(b.get("cut")))] += 1
    q, l = bits.get(b.get("ask")), b.get("answers")
    if b.get("source") != "reply" or not q or l not in L or OURS.get(l, "nobody") != "nobody": continue
    k = "broken off" if b.get("cut") else "in pieces" if len(q) > 1 else "said through"; N[k] += 1
    if k == "broken off": W[k][heard(q[-1][1] - .6, q[-1][1] + .6, l)] += 1
    if len(q) > 1:
        ws = [heard(p[1], r[0], l) for p, r in zip(q, q[1:])]; H += [r[0] - p[1] for p, r in zip(q, q[1:])]
        if k == "in pieces": W[k][ws[0]] += 1
n = sum(N.values()); print(n, "answers to people;", ", ".join(f"{k} {v} ({100 * v / n:.0f})" for k, v in N.most_common()))
for k in W: print(k + ":", ", ".join(f"{w} {c}" for w, c in W[k].most_common()))
print("all rows by source and cut:", dict(K)); print(f"holes {len(H)}, middle {st.median(H):.1f} s, longest {max(H):.1f}" if H else "")
