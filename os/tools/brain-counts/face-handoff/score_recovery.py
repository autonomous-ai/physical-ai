"""Require restoration after two prints and no transfer after zero or one."""
import csv
from itertools import product
import sys

if sys.argv[1:] == ["--stay"]:
    expected = {t for t in product(range(3), range(3), (1, 3, 5), range(8), range(4), (0, 1))
                if t[0] != t[1]}
    transferred = [set(), set()]
    for row in csv.DictReader(sys.stdin):
        key = tuple(int(row[k]) for k in ("from", "to", "gap", "phase", "delivery", "injected"))
        expected.remove(key)
        if row["ever_old"] != "0" or row["open"] != "1" or row["same_track"] != "1":
            transferred[key[-1]].add(key[:3])
    if expected:
        raise ValueError("incomplete replacement run")
    for n, cases in enumerate(transferred):
        print(n, "injected,", len(cases), "of 18 with transfer, track change or closure")
    if any(transferred):
        raise SystemExit("replacement control failed")
    raise SystemExit(0)

runs = {}
for row in csv.DictReader(sys.stdin):
    key = tuple(int(row[k]) for k in ("series", "skip", "phase", "delivery", "prints"))
    if key in runs:
        raise ValueError("duplicate trial")
    runs[key] = row

cases = {k[:3] for k in runs}
if len(cases) != 9 or set(runs) != {(*c, d, n) for c, d, n in product(cases, range(4), range(3))}:
    raise ValueError("expected nine added splits, four offsets, three reading conditions")

passed = True
for n in range(3):
    rows = [r for k, r in runs.items() if k[-1] == n]
    lost = sum(r["lost"] == "1" for r in rows)
    opened = sum(r["open"] == "1" for r in rows)
    early = sum(any(r[k] and (n < 2 or int(r[k]) <= int(r["second"]))
                    for k in ("world_back", "mark_back")) for r in rows)
    restored = sum(all(r[k] == "1" for k in ("track", "visit", "drink", "open")) for r in rows)
    print(n, "prints:", lost, "lost,", opened, "open,", early, "early,", restored, "restored")
    passed &= lost == opened == 36 and early == 0 and restored == (36 if n == 2 else 0)
if not passed:
    raise SystemExit("recovery bar missed")
