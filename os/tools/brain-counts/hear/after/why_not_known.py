#!/usr/bin/env python3
"""Of the taken lines: why isn't it known whether the one who speaks is turned to the lamp? Each line counted once, at the first reason that holds.

    why_not_known.py MARKS.json TAKEN.json FACTS.json LINE FACES BODIES JOINTS [OUT.json]"""
import bisect, collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
a = sys.argv; M, P, R = (json.load(open(p)) for p in a[1:4]); P = {p["line"]: p for p in P}
U, L = {}, {}
for h, b in rows(a[4]):
    if b.get("until_us"): U[b["line"]] = b["until_us"]
    if b.get("final"): L[b["line"]] = (h["at_unix_ms"], h["at_us"], b)
F = sorted(((h["at_unix_ms"] - (b.get("age_ms") or 0), b.get("faces") or []) for h, b in rows(a[5])), key=lambda x: x[0]); FT = [x[0] for x in F]
B = sorted(((h["at_unix_ms"], b.get("bodies") or []) for h, b in rows(a[6])), key=lambda x: x[0]); BT = [x[0] for x in B]
J = sorted(((h["at_unix_ms"], b["position"]) for h, b in rows(a[7])), key=lambda x: x[0]); JT = [x[0] for x in J]
cut = lambda S, T, x, y: [v[1] for v in S[bisect.bisect(T, x):bisect.bisect(T, y)]]
say = lambda f: (f.get("speaking") or {}).get("state"); wide = lambda f: f["xmax"] - f["xmin"]
def why(l):
    s, e = L[l][0] - (L[l][1] - L[l][2]["start_us"]) / 1000 - 200, L[l][0] - (L[l][1] - U.get(l, L[l][1])) / 1000 + 200
    looks = cut(F, FT, s, e); some = [f for x in looks for f in x]; more = {}
    if not looks: return "the eyes looked at nothing in that time", more
    if not some:
        body = [b for x in cut(B, BT, s, e) for b in x]; j = cut(J, JT, s, e)
        more = dict(moved=bool(j) and max(max(c) - min(c) for c in zip(*j)) > .1, seen_30s_before=any(cut(F, FT, s - 30000, s)), pitch=round(st.median(x[4] for x in j), 2) if j else None)
        if body:
            k = [b["keypoints"] for b in body]; head = st.median(st.mean(q["score"] for q in x[:3]) for x in k); more["head"] = round(head, 2); more["top"] = round(st.median(min(q["y"] for q in x[:5]) for x in k), 2)
            return "somebody's body in view, but no face", more
        return "nobody in view at all", more
    yes = {f["id"] for f in some if say(f) == "yes"}; more = dict(width=round(st.median(wide(f) for f in some), 3), faces=max(map(len, looks)), yes=len(yes))
    if len(yes) > 1: return "two whose lips move", more
    if yes: return "the speaker known, but the face too small to tell its turn", more
    big = [f for f in some if f.get("facing") is not None]
    if not big: return "a face, but too small", more
    v = [abs(f["yaw"]) for f in big if f.get("yaw") is not None]; more["yaw"] = round(st.median(v), 2) if v else None
    if v and st.median(v) > .7: return "a face, but from the side (more than 40 degrees)", more
    if all(say(f) == "unknown" for f in big): return "a face large and straight enough, its lips not read", more
    return "a face large and straight enough, its lips read as not speaking", more
if __name__ == "__main__":
    side = lambda l: "for it" if M[l][0] not in "SO" and M[l][1] != "w" else "not" if M[l][0] in "SO" else None
    C, O = collections.Counter(), {}
    for l in R:
        if side(l) is None: continue
        if R[l]["the speaking face faces it"] is not None: C[("known", side(l))] += 1; continue
        w, m = why(l); C[(w, side(l))] += 1; O[l] = (w, m, side(l), P[l]["why"])
    for w in sorted({k[0] for k in C}, key=lambda w: -C[(w, "for it")] - C[(w, "not")]): print(f"| {w} | {C[(w, 'for it')] + C[(w, 'not')]} | {C[(w, 'for it')]} | {C[(w, 'not')]} |")
    for l, (w, m, s, y) in O.items(): print("  ", w[:44], s, y, m)
    if len(a) > 8: json.dump(O, open(a[8], "w"))
