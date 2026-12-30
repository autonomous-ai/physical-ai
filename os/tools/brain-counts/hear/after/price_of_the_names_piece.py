#!/usr/bin/env python3
"""The name's second reading, by day: how many lines that were rightly somebody else's would have their piece read by each of the two mends, and so could become a call if it says "Lamp"? The most it can cost.

    price_of_the_names_piece.py DAY OURS.json      DAY: the folder with one file a topic (hearing/line name/heard call/verdict); OURS: played_by_us.py's, so that our own clips stand apart

A line and its sign as in Hearing's `named_too_late.py` (0.5 and more, the last telling, not `rising`), but the sign up to 1.5 s behind the line's begin: "whether anybody spoke before the piece" lets those in, as the piece opens 1.5 s before the sign.
  the reader's mend: first sign within 0.5 s (soon), and a talk open, which isn't looked at here · the "Hey": 0.5 to 1.5 s (late), whether a talk is open or not. Only lines with no "lamp" in the words, settled as not the lamp's. Counts, no words."""
import collections, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lines import messages
def main(day, ours):
    ours = json.load(open(ours)); H, L, V = [], {}, {}
    for a, t, b in messages(os.path.expanduser(day), ("hearing/line", "name/heard", "call/verdict")):
        if t == "name/heard":
            if not b.get("rising") and (b.get("score") or 0) >= .5 and b.get("hearing"): H.append((a, b["hearing"], b["score"]))
        elif t == "hearing/line": L.setdefault(b["line"], []).append((a, b))
        elif t == "call/verdict":
            if b.get("settled"): V[b["line"]] = bool((b.get("called") or {}).get("open"))
    N = collections.Counter(); hours = set(); k = 0; H.sort()
    for i, its in L.items():
        if i not in ours: continue  # outside the hours that OURS was made for
        k += 1
        begin, (over, last) = its[0][1].get("start_us"), its[-1]; hours.add(over // 3600000)
        if not begin or not last.get("final"): continue
        near = [h for h in H if -1_500_000 <= h[1] - begin <= 1_500_000 and h[0] <= over]
        if not near: continue
        at, us, sc = min(near); d = (us - begin) / 1e6; lamp = bool(re.search(r"\blamp", last.get("words") or "", re.I))
        N[("late" if d > .5 else "soon"), "lamp in the words" if lamp else "no lamp", {True: "the lamp's", False: "somebody else's"}.get(V.get(i), "no verdict"), {"nobody": "people", "played": "our clips", "beside": "beside our clips"}.get(ours.get(i), "not told")] += 1
        if not lamp and V.get(i) is False: N["SURE", "late" if d > .5 else "soon", ours.get(i)] += sc >= .9
    print(k, "lines,", len(hours), "hours with a line")
    for key, n in sorted(N.items(), key=str): print(n, *key)
main(*sys.argv[1:])
