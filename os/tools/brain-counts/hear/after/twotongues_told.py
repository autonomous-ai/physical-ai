#!/usr/bin/env python3
"""What the lamp did with each line of twotongues: taken for it or let go, and was anything read at all? twotongues_told.py RUN [WITH-OTHER-RUN]. Counts by kind; no words but the list's own ids."""
import collections, gzip, json, os, sys
def cases(run):
    p = os.path.join(run, "cases.jsonl"); f = gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p)
    with f: yield from map(json.loads, f)
for run in sys.argv[1:]:
    K = collections.defaultdict(list)
    for c in cases(run):
        said = c.get("said") or []
        for i, s in enumerate(said):
            end = said[i + 1]["from"] if i + 1 < len(said) else 9e15; E = [e for e in c["events"] if s["from"] <= e["at"] < end and e.get("b")]
            read = any((e["b"].get("words") or "").strip() for e in E if e["t"] == "hearing/line"); taken = any(e["b"].get("settled") and e["b"]["called"].get("open") for e in E if e["t"] == "call/verdict")
            spoke = any(e["t"] == "voice/line" and e["at"] > s["to"] for e in E); K[str(c.get("kind")) + (", second line" if i else "")].append((c["id"], read, taken, spoke))
    print(os.path.basename(run.rstrip("/")))
    for k, r in sorted(K.items()):
        print(f"  {k:52} {len(r):3} | read {sum(x[1] for x in r):3} | taken for it {sum(x[2] for x in r):3}, let go {sum(not x[2] for x in r):3} | said something {sum(x[3] for x in r):3} | taken:", " ".join(x[0] for x in r if x[2])[:140])
