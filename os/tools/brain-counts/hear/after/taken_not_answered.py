#!/usr/bin/env python3
"""Questions asked by name that the lamp took as meant for it: was the question's line answered aloud at all?

    taken_not_answered.py [-v] RUN…     # taken: as in strict_calls.py, by its name or by at least half of its words, also cut out of a long line and taken late. Answered: a voice/line with `answers` = that line, or, where no line is linked, any voice/line begun from the call's end to the next call (told apart: "by time only"). "Silent": neither. "Within 15 s": by the voice/line, which is written only when the answer is through: no waiting time, for that take first_sound.py. Counts and case names; needs lines.py."""
import collections, gzip, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import base64
from lines import messages
T = ("hearing/line", "call/verdict", "voice/line")
N = re.compile(r"^\W*((hey|hi|hello|ok|okay)\W+)?lamp\b\W*", re.I); STOP = set("the a an is are to of in on it what how who which do does did with me you i and for".split()); NUM = {"17": "seventeen", "4": "four", "25": "twenty"}
W = lambda s: {NUM.get(w, w) for w in re.findall(r"[a-z0-9]+", s.lower())} - STOP
def read(p):
    b = next((p + n for n in ("/bus.jsonl", "/bus.jsonl.gz") if os.path.exists(p + n)), None)
    yield from messages(b or p + "/lamp", T)
ALL = collections.Counter()
for r in [x for x in sys.argv[1:] if x != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next(d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n))
    C = [json.loads(l) for l in (gzip.open if p.endswith("gz") else open)(p, "rt") if l.strip()]; L, A = {}, []
    for a, t, b in read(d):
        if t == "voice/line": A.append((a, b.get("answers"))); continue
        x = L.setdefault(b["line"], dict(id=b["line"], t=a, last=a, w=[], v=None)); x["last"] = a
        if t == "hearing/line" and b.get("words"): x["w"].append(b["words"])
        elif t == "call/verdict" and b.get("settled"): x["v"] = b; x["at"] = a
    S = sorted((s["from"], s["to"], c["id"], s["words"]) for c in C for s in c["said"] if s.get("from")); n = collections.Counter(); out = []; late = []
    for k, (a, z, i, w) in enumerate(S):
        want = W(N.sub("", w))
        if not N.search(w) or not want: continue
        nxt = S[k + 1][0] if k + 1 < len(S) else z + 40000; n["calls"] += 1
        good = lambda x: max([len(want & W(y)) / len(want) for y in x["w"]] + [0])
        mine = [x for x in L.values() if x["v"] and (x["v"].get("called") or {}).get("open") and x["at"] < max(nxt, z + 30000) and x["last"] >= a and x["t"] <= z + 30000 and good(x) >= .5]
        if not mine: continue
        n["taken"] += 1; ids = {x["id"] for x in mine}
        s = [t for t, q in A if q in ids and t >= a]
        if s: n["answered"] += 1; e = (min(s) - z) / 1000; n["within 15 s" if e <= 15 else "later"] += 1; late.append((i.split("-")[-1], round(e, 1))) if e > 15 else None
        else:
            k2 = "by time only" if any(z - 500 <= t < nxt for t, _ in A) else "silent"; n[k2] += 1; out.append((i, k2, "next call after %.0f s" % ((nxt - z) / 1000)))
    ALL += n; print(f"{os.path.basename(d):24}", dict(n), *((out, "later than 15 s:", late) if "-v" in sys.argv else ()))
print("TOGETHER", dict(ALL))
