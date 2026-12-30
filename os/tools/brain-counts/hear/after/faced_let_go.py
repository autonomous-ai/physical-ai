#!/usr/bin/env python3
"""The same two facts over ALL of a day's lines with words: how often do they hold at those the judge let go, and at those it took?

    faced_let_go.py LINE VERDICT PLAYED WORLD_EVENTS [OURS.json]     # OURS {line: "nobody"|"played"|"beside"}: only "nobody" counts; a file behind it gets the lines where both hold, with words"""
import bisect, collections, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
a = sys.argv
F = {e.get("ref") for h, b in rows(a[4]) for e in b.get("entries") or b.get("events") or [b] if e.get("kind") == "faced_line"}
S = sorted(h["at_unix_ms"] for h, b in rows(a[3]) if b.get("level", 1)); V = {b["line"]: b for h, b in rows(a[2]) if b.get("line")}
ours = json.load(open(a[5])) if len(a) > 5 else {}; C = collections.defaultdict(collections.Counter); OUT = os.fdopen(os.open(a[6], os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") if len(a) > 6 else None   # words: stays on its Mac
L = {b["line"]: (h, b) for h, b in rows(a[1]) if b.get("final")}   # a line finished anew counts once, as it stood last
for h, b in L.values():
    if not b.get("final") or not (b.get("words") or "").strip() or b["line"] not in V or ours.get(b["line"], "nobody") != "nobody": continue
    c = V[b["line"]].get("called") or {}; t = h["at_unix_ms"] - (h["at_us"] - b["start_us"]) / 1000; i = bisect.bisect(S, t); near = bool(i) and t - S[i - 1] < 20000
    if near and b["line"] in F and len(a) > 6: json.dump({"line": b["line"], "open": c.get("open"), "why": c.get("why"), "score": V[b["line"]].get("score"), "words": b["words"], "gone_s": round((t - S[i - 1]) / 1000, 1)}, OUT); OUT.write("\n")
    C[(bool(c.get("open")), c.get("why"))][("faced " if b["line"] in F else "not faced ") + ("+ just spoken" if near else "+ long silent")] += 1
for k, v in sorted(C.items(), key=str): print(k, sum(v.values()), dict(v))
