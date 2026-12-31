#!/usr/bin/env python3
"""Calls among others, from records of our own played lists: each time the mind was asked whose the words are, what it said, and
whether a yes that reached the last word was followed by more words. No model. Prints codes, numbers and times, never words.

    python3 -I earlier_yes.py RUN...    each a folder with bus.jsonl.gz and cases.jsonl.gz
"""
import bisect, collections, gzip, json, sys
SUM = collections.Counter()
def rows(p):
    for l in gzip.open(p, "rt"):
        try: yield json.loads(l)
        except ValueError: pass
keep = []
for run in sys.argv[1:]:
    cases = [c for c in rows(run + "/cases.jsonl.gz") if c.get("said")]
    asked, said, ends = collections.defaultdict(list), collections.defaultdict(list), {}
    for m in rows(run + "/bus.jsonl.gz"):
        b = m.get("b")
        if not isinstance(b, dict): continue
        if m["t"] == "hearing/line" and b.get("since_name"): asked[b["line"]].append((m["at"], b))
        elif m["t"] == "hearing/line" and b.get("final"): ends[b["line"]] = m["at"]
        elif m["t"] == "call/pause" and b.get("finished") not in ("asked", None): said[b["line"]].append((m["at"], b))
    for line, asks in asked.items():
        at = asks[0][0]
        case = next((c for c in cases if c["a"] - 500 <= at <= c["z"]), None)
        out = []
        for t, b in asks:
            a = next((x for x in said[line] if x[1].get("until_us") == b.get("until_us") and x[0] >= t), None)
            n = len(b["words"].split())
            out.append((t, n, a and a[0], a and a[1].get("theirs"), a and a[1]["finished"], b["words"], b.get("name_in_line")))
        keep.append(dict(run=run, case=case and case["id"], line=line, asks=out, end=ends.get(line), said=case and case["said"]))
        SUM["lines asked"] += 1; SUM["asks"] += len(out)
        yes = [i for i, o in enumerate(out) if o[3]]
        cut = [i for i in yes if out[i][3][1] < out[i][1]]
        whole = [i for i in yes if out[i][3][1] >= out[i][1]]
        SUM["a cut"] += bool(cut); SUM["a yes to the last word"] += bool(whole)
        dropped = [i for i in whole if i + 1 < len(out)]
        if dropped:
            i = dropped[0]
            nxt = next((j for j in cut if j > i), None)
            SUM["such a yes, then more words"] += 1
            SUM["  a later ask cut" if nxt else "  no later ask cut"] += 1
            print(run[:22], case and case["id"], "asks", len(out), "yes at", i, [o[3] and (o[3], o[1]) or o[4] for o in out][:14], "later cut after", nxt and round((out[nxt][2] - out[i][2]) / 1000, 1))
print(dict(SUM)); json.dump(keep, open("earlier_yes.json", "w"))
