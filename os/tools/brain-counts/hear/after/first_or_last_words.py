#!/usr/bin/env python3
"""Calls by name said while the lamp spoke, beside those into its silence: which of our words stand in the best line, the first half's or the second's?

    first_or_last_words.py RUN…      # small words and numbers are left out of the halves; "lamp" counted apart. Counts alone."""
import collections, gzip, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from how_soon_there import one, find, LAMP
from lines import messages
SMALL = set("the a an is are to of in on it with me you i and for hey hi one now".split()); w = lambda s: [x for x in re.findall(r"[a-z]+", s.lower()) if x not in SMALL]
T = collections.defaultdict(collections.Counter)
for r in sys.argv[1:]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n))
    S = [s for c in map(json.loads, filter(str.strip, gzip.open(p, "rt") if p.endswith("gz") else open(p))) for s in c.get("said") or [] if s.get("from") and LAMP.search(s["words"]) and s["words"].lower().startswith("hey")]
    M = list(messages(find(d), ("speaker/played", "hearing/line"))); on = [a for a, t, b in M if t == "speaker/played" and b.get("of") and (b.get("level") or 0) > .001]; L = collections.defaultdict(list)
    for a, t, b in M:
        if t == "hearing/line" and b.get("words"): L[b["line"]].append((a, b["words"]))
    for s, o in zip(S, one(d)):
        if o[1] in ("asleep", "line called before"): continue
        q = [x for x in w(s["words"]) if x != "lamp"]
        if len(q) < 2: continue
        k = "over its voice" if any(s["from"] - 1000 <= a <= s["from"] + 1500 for a in on) else "into its silence"
        N = [x for m in L.values() for x in m if s["from"] <= x[0] <= s["to"] + 9000]; best = max(N, key=lambda x: (len(set(q) & set(w(x[1]))), x[0]), default=(0, "")); B = set(w(best[1]))
        h = (len(q) + 1) // 2; T[k]["calls"] += 1; T[k]["lamp"] += "lamp" in B
        T[k]["first"] += sum(x in B for x in q[:h]); T[k]["of first"] += h; T[k]["last"] += sum(x in B for x in q[h:]); T[k]["of last"] += len(q) - h
        T[k]["hey, or a name in its place"] += bool(re.search(r"\b(hey|hi|okay|hello)\b", best[1], re.I)) if best[1] else 0
for k, c in T.items(): print(f"{k:17} calls {c['calls']} | \"lamp\" in the best line {c['lamp']} | \"hey\" {c['hey, or a name in its place']} | first half {c['first']} of {c['of first']} | second half {c['last']} of {c['of last']}")
