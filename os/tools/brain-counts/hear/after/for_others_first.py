#!/usr/bin/env python3
"""Two questions to a day's record. Numbers alone.
 1. Of the lines that were the lamp's in the end, how many were told "for others" earlier, by their first words at a pause? By how many words, and was the lamp speaking then?
 2. Where somebody cut in on an answer and the lamp broke it off: how long after they began was it known that the line was the lamp's?
    for_others_first.py DAY_FOLDER OURS.json"""
import bisect, collections, glob, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
F, OURS = sys.argv[1], json.load(open(sys.argv[2]))
def R(t): f = glob.glob(f"{F}/{t}.jsonl") + glob.glob(f"{F}/{t}.jsonl.gz"); return rows(f[0]) if f else []
W, S, N = collections.defaultdict(list), {}, collections.defaultdict(list)
for h, b in R("hearing_line"):
    W[b["line"]].append((h["at_us"] / 1e6, len((b.get("words") or "").split()))); S.setdefault(b["line"], (b.get("start_us") or 0) / 1e6)
O, V, FIRST = collections.defaultdict(list), {}, {}
for h, b in R("call_pause"):
    if b.get("to_others") is not None: O[b["line"]].append((h["at_us"] / 1e6, b["to_others"]))
for h, b in R("call_verdict"):
    op = bool((b.get("called") or {}).get("open"))
    if op: FIRST.setdefault(b["line"], h["at_us"] / 1e6)
    if b.get("settled"): V[b["line"]] = op
bits = collections.defaultdict(list); sound = []
for h, b in R("speaker_played"):
    if (b.get("level") or 0) > .001 and b.get("of"): bits[b["of"]].append(h["at_us"] / 1e6); sound.append(h["at_us"] / 1e6)
sound.sort(); loud = lambda t: bool(sound[bisect.bisect(sound, t - 1.5):bisect.bisect(sound, t + .1)])
for who in ("nobody", "played"):
    its = [l for l, o in V.items() if o and OURS.get(l, "nobody") == who]; asked = [l for l in its if O[l]]
    first = [(l, O[l][0]) for l in its if O[l] and O[l][0][1]]; ever = [(l, next(t for t, x in O[l] if x)) for l in its if any(x for _, x in O[l]) and next(t for t, x in O[l] if x) < FIRST.get(l, 1e18)]
    wn = lambda l, t: next((k for a, k in reversed(W[l]) if a <= t), 0)
    print(f"{'people' if who == 'nobody' else 'our lists'}: {len(its)} lines the lamp's; told 'for others' before that: {len(ever)}; words then: {sorted(wn(l, t) for l, t in ever)}; the lamp was speaking: {sum(loud(t) for l, t in ever)}; put right after, s: {[round(FIRST[l] - t, 1) for l, t in ever if l in FIRST]}")
    lo = [l for l in its if l in S and loud(S[l] + .2)]; el = [l for l, t in ever if l in lo]
    print(f"   of them begun while it spoke: {len(lo)}, told 'for others' first {len(el)}")
out = []
for h, b in R("voice_line"):
    if b.get("source") != "reply" or not b.get("cut") or not b.get("answers") or not bits.get(b.get("ask")) or OURS.get(b["answers"], "nobody") != "nobody": continue
    x = bits[b["ask"]][-1]; c = [l for l in FIRST if l in S and l != b["answers"] and x - 1.5 <= S[l] <= x + 1.5 and V.get(l)] or [l for l in FIRST if l in S and l != b["answers"] and S[l] <= x <= FIRST[l] + .5 and V.get(l)]
    if not c: out.append(None); continue
    l = min(c, key=lambda l: abs(S[l] - x)); w = next((a for a, k in W[l] if k), None); out.append((round(FIRST[l] - S[l], 1), round(w - S[l], 1) if w else None, round(x - S[l], 1)))
g = [o for o in out if o]; k = sorted(o[0] for o in g); print(f"broken off {len(out)}, laid out {len(g)}: known for the lamp, s after they began: {k}; middle {st.median(k) if k else 0}; over 1 s {sum(a > 1 for a in k)}, over 2 s {sum(a > 2 for a in k)} | first words told after: {sorted(o[1] for o in g if o[1] is not None)} | silent today after: {sorted(o[2] for o in g)}")
g = [o for o in g if -1 <= o[2] <= .5]; k = sorted(o[0] for o in g); print(f"   only those who began as it spoke: {len(k)}, known after {st.median(k):.1f} s in the middle, within 1 s {sum(a <= 1 for a in k)}, within 2 s {sum(a <= 2 for a in k)}; first settled words after {st.median([o[1] for o in g if o[1] is not None]):.1f} s")
q = [l for l in V if not V[l] and OURS.get(l, "nobody") == "nobody" and l in S and loud(S[l] + .2)]; print(f"   begun as it spoke and for others in the end: {len(q)}, told so while still open {sum(any(x for _, x in O[l]) for l in q)}")
