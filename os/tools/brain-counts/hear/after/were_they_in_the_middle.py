#!/usr/bin/env python3
"""The mind said "they may go on" at a pause of somebody's line that was the lamp's. Did they? By the record: did more words come in that line behind that pause? Numbers alone.
    were_they_in_the_middle.py DAY_FOLDER OURS.json"""
import sys, os, json, glob, bisect, collections, statistics as st
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
F, O = sys.argv[1], json.load(open(sys.argv[2]))
f = lambda t: (glob.glob(f"{F}/{t}.jsonl") + glob.glob(f"{F}/{t}.jsonl.gz"))[0]
snd = sorted(h["at_us"] / 1e6 for h, b in rows(f("speaker_played")) if (b.get("level") or 0) > .001)
S, W, P, V, E = {}, collections.defaultdict(list), collections.defaultdict(lambda: collections.defaultdict(list)), {}, {}
for h, b in rows(f("hearing_line")):
    l = b["line"]
    if b.get("start_us") is not None: S.setdefault(l, b["start_us"] / 1e6)
    W[l].append((h["at_us"] / 1e6, b.get("until_us") or 0, len((b.get("words") or "").split())))
for h, b in rows(f("call_verdict")):
    if b.get("settled"): V[b["line"]] = bool((b.get("called") or {}).get("open"))
for h, b in rows(f("call_pause")):
    if b.get("finished") in ("no", "yes"): P[b["line"]][b["until_us"]].append((h["at_us"] / 1e6, b["finished"]))
R = collections.defaultdict(list)
for l, o in V.items():
    if not o or O.get(l, "nobody") != "nobody" or l not in S: continue
    over = bool(snd[bisect.bisect(snd, S[l] - .3):bisect.bisect(snd, S[l] + .4)])
    for u, q in P[l].items():
        q.sort(); no = [t for t, x in q if x == "no"]
        if not no: continue
        had = max([k for a, _, k in W[l] if a <= no[0]] or [0]); after = [(a, k) for a, _, k in W[l] if a > no[0] + .3 and k > had]
        yes = next((t for t, x in q if x == "yes"), None)
        R["over its voice" if over else "in the quiet"].append((len(no), bool(after), (min(a for a, k in after) - u / 1e6) if after else None, (yes - u / 1e6) if yes else None, had))
for k, g in R.items():
    for n, name in ((1, 'any "no"'), (3, "three and more")):
        y = [x for x in g if x[0] >= n]; on = [x for x in y if x[1]]; off = [x for x in y if not x[1]]
        m = lambda v: f"{st.median(v):.1f}" if v else "-"
        print(f"{k}, {name}: {len(y)} pauses | went on {len(on)}, their next words after {m([x[2] for x in on])} s, nine in ten {m(sorted([x[2] for x in on])[int(.9*len(on)):][:1])} | said no more {len(off)}, waited till the yes {m([x[3] for x in off if x[3]])} s, over 2 s {sum((x[3] or 0) > 2 for x in off)}, words then {m([x[4] for x in off])}")
