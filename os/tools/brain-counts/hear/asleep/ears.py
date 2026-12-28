"""Asleep, its ears opened by a sound like its name (contract 0.543): what came of each opening? ears.py SESSION [CASES.jsonl] [-v]
Per opening: the score, how long the ears were open, whether the lamp woke by it (gate/senses open for another reason), and whether a played call was the cause (a case's line begun up to 6 s before). Minutes asleep beside it."""
import sys, os, collections
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from tonight import load, cases; from cut import rows
s = sys.argv[1]; P = [x for x in sys.argv[2:] if x != "-v"]; N, Y, G, A = load(s); said = [(x["from"], x["to"], x["words"]) for f in P for c in cases(f) for x in c.get("said") or []]
end = max([t for t, _ in G] + A + [x[1] for x in said]); G.append((end, "end")); slept = sum(b[0] - a[0] for a, b in zip(G, G[1:]) if a[1] in ("asleep", "ears")); R = []
for (t, st), (u, nx) in zip(G, G[1:]):
    if st != "ears": continue
    call = [w for a, b, w in said if a - 500 <= t <= b + 6000]; near = [ms for ms, at in N.values() if ms <= t <= ms + 4000]
    R.append(dict(t=t, open_ms=u - t, then=nx, call=call[-1] if call else None))
direct = sum(a[1] == "asleep" and b[1] == "open" for a, b in zip(G, G[1:]))
for nm, Z in (("by a played line", [r for r in R if r["call"]]), ("by anything else", [r for r in R if not r["call"]])):
    o = sorted(r["open_ms"] for r in Z); print(nm, "| ears opened", len(Z), "| woke", sum(r["then"] == "open" for r in Z), "| then", dict(collections.Counter(r["then"] for r in Z)), "| open for ms, middle", o[len(o) // 2] if o else "-")
print(f"asleep {slept / 60000:.1f} min | woken without the ears opening first (a hand, the button, or an older build) {direct} | sure sounds in all {len(N)}")
if "-v" in sys.argv: [print("  ", r["t"], r["open_ms"], r["then"], (r["call"] or "")[:50]) for r in R]
