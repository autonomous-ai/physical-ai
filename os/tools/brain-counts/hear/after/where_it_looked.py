#!/usr/bin/env python3
"""Of the taken lines with no face in view: was the camera turned away from where faces were seen in the ten minutes around, and is the body it names one?

    where_it_looked.py WHY.json LINE FACES BODIES JOINTS      # WHY as why_not_known.py wrote it"""
import bisect, collections, json, math, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
a = sys.argv; W = json.load(open(a[1])); L = {b["line"]: h["at_unix_ms"] - (h["at_us"] - b["start_us"]) / 1000 for h, b in rows(a[2]) if b.get("final")}
F = sorted((h["at_unix_ms"] - (b.get("age_ms") or 0), len(b.get("faces") or [])) for h, b in rows(a[3])); FT = [x[0] for x in F]
B = sorted((h["at_unix_ms"], max([x["score"] for x in b.get("bodies") or []] or [0])) for h, b in rows(a[4])); BT = [x[0] for x in B]
J = sorted((h["at_unix_ms"], b["position"][0], b["position"][4], b["position"][1], b["position"][2]) for h, b in rows(a[5])); JT = [x[0] for x in J]
def at(t):
    i = bisect.bisect(JT, t); return J[min(i, len(J) - 1)][1:]
q = lambda v: [round(x, 2) for x in st.quantiles(v, n=4)] if len(v) > 3 else v
wf, nf = [], []
for t, n in F[::7]:
    i = bisect.bisect(BT, t)
    if 0 < i < len(B) and abs(B[i][0] - t) < 1000: (wf if n else nf).append(B[i][1])
print("body's score, quarters: a face in view", q(wf), "| no face", q(nf), "| over 0.4:", round(100 * st.mean(x > .4 for x in wf)), round(100 * st.mean(x > .4 for x in nf)), "of 100")
C = collections.Counter(); D = []
for l, (w, m, side, y) in W.items():
    if not (w.startswith("nobody") or w.startswith("somebody's body")): continue
    t = L[l]; near = [x[0] for x in F[bisect.bisect(FT, t - 300000):bisect.bisect(FT, t + 300000)] if x[1]]; here = at(t); i = bisect.bisect(BT, t); score = round(max([x[1] for x in B[i:i + 8]] or [0]), 2)
    if not near: k = "no face seen in the five minutes before or after, wherever it looked"
    else:
        # where it looked at the looks with a face, the nearest pose of them to this one
        d = [max(abs(at(u)[0] - here[0]), abs(at(u)[1] + at(u)[2] + at(u)[3] - here[1] - here[2] - here[3])) for u in near[::3]]; m = min(d); share = st.mean(x < .2 for x in d); D.append(m)
        k = "it looked where faces were seen, too, and none was there now" if m < .2 else "it looked elsewhere: every face of those minutes was seen from another pose"
    C[(k, side)] += 1; C[("BODY over 0.4", side)] += score > .4
    print("  ", side, y, w[:14], "body", score, "|", k[:30], "| faces in the 10 min", len(near), "nearest pose", round(min(d), 2) if near else None, "| nearest in time s", round(min(abs(u - t) for u in near) / 1000) if near else None)
for k, n in sorted(C.items()): print(n, k)
