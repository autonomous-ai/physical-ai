"""Count every ordered pair and placement once, requiring all eight phases."""
import csv
from itertools import product
import sys

trials = {}
for r in csv.DictReader(sys.stdin):
    key = tuple(int(r[n]) for n in ("from", "to", "gap", "dx", "phase", "delivery"))
    if key in trials:
        raise ValueError("duplicate trial")
    trials[key] = r

cases = list(product(range(3), range(3), (0, 1, 3, 5, 6), (0, 150)))
if set(trials) != {(*c, p,d) for c in cases for p in range(8) for d in range(4)}:
    raise ValueError("need 90 cases at eight phases and four delivery offsets each")

fields = "new_id unlike again ever_old right one two probe any_cut".split()
print("same-person placement cases", *fields)
for same, dx in product((True, False), (0, 150)):
    for gaps in ((0,), (1,), (3,), (5,), (6,)):
        part = [c for c in cases if (c[0] == c[1]) == same and c[2] in gaps and c[3] == dx]
        rows = [[trials[(*c, p,d)] for p in range(8) for d in range(4)] for c in part]
        counts = [sum(all(r[f] == "1" for r in row) for row in rows) for f in fields]
        print(same, (dx, gaps), len(rows), *counts)
        print("  phase totals", 32 * len(rows),
              *(sum(int(r[f]) for row in rows for r in row) for f in fields))
        times = [int(r["split_ms"]) for row in rows for r in row if r["split_ms"]]
        if times:
            print("  first track change (ms)", min(times), max(times))
