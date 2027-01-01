#!/usr/bin/env python3
"""Lines of people that were the lamp's and were judged done: how often did a next line with words begin within 3 s of their last word? Numbers alone; -v prints the pairs, for this Mac only.
    went_on_after_done.py DAY_FOLDER OURS.json [-v]"""
import sys, os, json, glob, bisect, collections, statistics as st
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
F, O, v = sys.argv[1], json.load(open(sys.argv[2])), "-v" in sys.argv
f = lambda t: (glob.glob(f"{F}/{t}.jsonl") + glob.glob(f"{F}/{t}.jsonl.gz"))[0]
L, V, Y = {}, {}, {}
for h, b in rows(f("hearing_line")):
    x = L.setdefault(b["line"], {"s": None, "u": 0, "w": "", "end": None, "who": None})
    if b.get("start_us") is not None and x["s"] is None: x["s"] = b["start_us"] / 1e6
    if (b.get("words") or "").strip(): x["w"] = b["words"]
    if b.get("until_us"): x["u"] = b["until_us"] / 1e6
    if b.get("final"): x["end"] = h["at_us"] / 1e6
for h, b in rows(f("call_verdict")):
    if b.get("settled"): V[b["line"]] = bool((b.get("called") or {}).get("open"))
for h, b in rows(f("call_pause")):
    if b.get("finished") == "yes": Y.setdefault(b["line"], []).append((b["until_us"] / 1e6, h["at_us"] / 1e6))
first = [h["at_us"] / 1e6 for h, b in rows(f("speaker_played")) if (b.get("level") or 0) > .001]; first.sort()
order = sorted((x["s"], l) for l, x in L.items() if x["s"] and x["w"].strip()); S = [s for s, _ in order]
n = 0; hit = []
for l, o in V.items():
    if not o or O.get(l, "nobody") != "nobody" or l not in Y or not L.get(l, {}).get("w"): continue
    n += 1; u = Y[l][-1][0]
    nx = [q for s, q in order[bisect.bisect(S, u - .2):bisect.bisect(S, u + 3)] if q != l and O.get(q, "nobody") == "nobody"]
    if nx: q = nx[0]; hit.append((l, q, L[q]["s"] - u, bool(first[bisect.bisect(first, u):bisect.bisect(first, L[q]["s"] + .2)]), V.get(q)))
print(f"{n} lines judged done; another line with words within 3 s {len(hit)}, of these the lamp already spoke {sum(h[3] for h in hit)}, the next taken for the lamp's {sum(bool(h[4]) for h in hit)}")
if v:
    for i, (l, q, d, sp, t) in enumerate(hit): print(f"{i:3} {d:+.1f}{' L' if sp else '  '}{' !' if t else '  '} {L[l]['w'][-90:]}  ||  {L[q]['w'][:90]}")
# and in the same line: words of a later stretch behind a first "yes"
W = collections.defaultdict(list)
for h, b in rows(f("hearing_line")): W[b["line"]].append((h["at_us"] / 1e6, (b.get("until_us") or 0) / 1e6, len((b.get("words") or "").split())))
import re
n = 0; g = []
for l, o in V.items():
    if not o or O.get(l, "nobody") != "nobody" or l not in Y or not L.get(l, {}).get("w") or re.search(r"sorry|ask me again|slow just|couldn't answer", L[l]["w"], re.I): continue
    n += 1; u, t = Y[l][0]; had = max([k for a, _, k in W[l] if a <= t] or [0])
    more = [(a, p) for a, p, k in W[l] if p > u + .5 and k >= had + 2]
    if had and more: p = more[0][1]; g.append((p - u, bool(first[bisect.bisect(first, t):bisect.bisect(first, min(p, t + 8))])))
print(f"   without the voice that kept saying sorry: {n}; went on in the same line behind a first yes {len(g)}, next pause within 3 s {sum(a <= 3 for a, _ in g)}, middle {st.median([a for a, _ in g] or [0]):.1f} s, the lamp spoke in between {sum(s for _, s in g)}")
