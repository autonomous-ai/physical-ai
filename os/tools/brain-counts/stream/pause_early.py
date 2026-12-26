"""pause_early.py (core-loop-m2, 27 Dec, 00:46, before any run; the PM, 8099158195, 1: count premature ends beside late ones).
The first look, 0.4 s after the last word, by the stream's model as built: "done" over words that aren't whole closes the line before they go on. The lines of pause_second.py. RUNS (1), two at once."""
import collections, concurrent.futures as cf, os
import pause_second as p
p.Q = open("../opening/pause_first.md").read().rstrip()
J = [(k, l, o) for _ in range(int(os.environ.get("RUNS", "1"))) for k, ls in p.LINES.items() for l, o in ls]
with cf.ThreadPoolExecutor(2) as e: R = list(e.map(lambda j: (j[0], j[1], p.ask("qwen", p.told(j[1], j[2]))), J))
for k in p.LINES: x = [r for r in R if r[0] == k]; print("ROW", k, len(x), dict(collections.Counter(r[2] for r in x)))
for k, l, w in R:
    if (k == "whole") != (w == "done"): print("   ", k, "|", l, "|", w)
