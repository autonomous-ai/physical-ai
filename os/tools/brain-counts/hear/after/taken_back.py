#!/usr/bin/env python3
"""Played lists: a line that was settled as the lamp's and then, over the second reading's words, as somebody else's, and the other way round. Which was right?

    taken_back.py [-v] RUN…      # RUN/cases.jsonl(.gz). Truth: a line with the words of a played sentence that holds "Lamp" was for the lamp"""
import collections, difflib, gzip, json, os, re, sys
N = lambda s: re.sub(r"[^a-z0-9 ]", "", s.lower()).split()
C, S, seen, runs = collections.Counter(), collections.defaultdict(set), set(), 0
def like(a, b):
    a, b = set(N(a)) - {"hey", "lamp", "the", "a", "is", "of", "in"}, set(N(b)) - {"hey", "lamp", "the", "a", "is", "of", "in"}
    return len(a & b) / max(1, min(len(a), len(b))) if a and b else 0
for r in [a for a in sys.argv[1:] if a != "-v"]:
    d = os.path.expanduser(r.rstrip("/")); p = next((d + n for n in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(d + n)), None)
    if not p: continue
    runs += 1
    for l in (gzip.open if p.endswith("gz") else open)(p, "rt", errors="replace"):
        try: c = json.loads(l)
        except ValueError: continue
        V, W = collections.defaultdict(list), collections.defaultdict(list)
        for e in c.get("events", []):
            b = e["b"]
            if e["t"] == "call/verdict" and b.get("line") and b.get("settled"): V[b["line"]].append((e["at"], bool((b.get("called") or {}).get("open")), (b.get("called") or {}).get("why"), b.get("said_to")))
            if e["t"] == "hearing/line" and b.get("final"): W[b["line"]].append((e["at"], b.get("words") or "", b.get("again")))
        said = [s["words"] for s in c.get("said", []) if s.get("words")]
        for line, v in V.items():
            if line in seen: continue
            seen.add(line); again = [w for w in W[line] if w[2] in ("better", "none")]
            C["lines settled"] += 1
            if not again: continue
            C["read again"] += 1
            a, z = v[0][1], v[-1][1]
            text = " ".join(w[1] for w in W[line]); best = max(said, key=lambda s: like(s, text), default=""); ok = like(best, text) >= .6
            truth = ("a call by its name" if re.search(r"\blamp\b", best, re.I) else "a played line without its name") if ok else "nobody's we played"
            if a != z:
                k = "taken, then given away" if a else "let go, then taken"
                C[(k, truth)] += 1; S[(k, truth)].add(os.path.basename(d) + c.get("id", "?"))
                if "-v" in sys.argv: print(k, "|", truth, "|", os.path.basename(d), c.get("id"), "| first:", W[line][0][1][:70], "| then:", again[-1][1][:70], "|", v[-1][3], "| played:", best[:60])
            else: C[("the same", truth)] += 1
print(runs, "plays |", {k: v for k, v in C.items() if isinstance(k, str)})
for k, v in sorted(((k, v) for k, v in C.items() if not isinstance(k, str)), key=lambda x: x[0]): print(f"{v:5}  {k[0]} · {k[1]}")
