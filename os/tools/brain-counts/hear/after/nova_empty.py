#!/usr/bin/env python3
"""Lines with 1.9 s of speech and more that went to the better reader alone: was a talk open as they began, how loud were they, and how many have no word? Numbers alone.

    nova_empty.py OURS.json LINE OPEN"""
import bisect, collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
OURS = json.load(open(sys.argv[1])); F = {}
for h, b in rows(sys.argv[2]):
    if b.get("final"): F.setdefault(b["line"], []).append(b)
O, keys = [], collections.Counter()
for h, b in rows(sys.argv[3]):
    keys[",".join(sorted(b))] += 1; O.append((h["at_us"] / 1e6, b))
O.sort(key=lambda x: x[0]); OT = [o[0] for o in O]
print("call/open says:", keys.most_common(3), {k: O[0][1][k] for k in O[0][1] if not isinstance(O[0][1][k], str)} if O else "")
def was(s):
    i = bisect.bisect(OT, s + .3) - 1
    if i < 0: return "not told"
    b = O[i][1]; return "a talk open" if b.get("open") else "none open"
T, B, D = collections.Counter(), collections.Counter(), collections.defaultdict(list)
for l, m in F.items():
    b, e = m[0], m[-1]; s = e.get("sound") or b.get("sound") or {}
    if OURS.get(l, "nobody") not in ("nobody", "beside") or (s.get("for_ms") or 0) < 1900: continue
    by = (b.get("sound") or {}).get("heard_by"); no = not (e.get("words") or "").strip(); un = e.get("words_unknown")
    if un: continue
    T[(by, was(b["start_us"] / 1e6), "no word" if no else "words")] += 1
    d = s.get("over_room_db")
    if by == "nova": B[("not told" if d is None else "14 dB and more" if d >= 14 else "under 6 dB" if d < 6 else "6 to 14 dB", no)] += 1
for by in ("nova", "parakeet"):
    for o in ("a talk open", "none open", "not told"):
        n, w = T[(by, o, "no word")], T[(by, o, "words")]
        if n + w: print(f"  first read by {by}, {o}: {n} of {n + w} without a word ({100 * n / (n + w):.0f})")
for k in ("14 dB and more", "6 to 14 dB", "under 6 dB", "not told"):
    n, w = B[(k, True)], B[(k, False)]
    if n + w: print(f"  nova, {k} over the room: {n} of {n + w} ({100 * n / (n + w):.0f})")
