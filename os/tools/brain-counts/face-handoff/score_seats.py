"""Compare paired World/Seen runs on the same dropout cases in two checkouts."""
import csv
import sys
from collections import defaultdict


def read(path):
    trials = defaultdict(dict)
    with open(path, newline="") as f:
        for row in csv.DictReader(f):
            key = tuple(int(row[k]) for k in ("series", "skip", "phase", "delivery"))
            trial = trials[key]
            endpoint = tuple(int(row[k]) for k in ("hide", "away", "look"))
            if endpoint in trial:
                raise ValueError("duplicate trial endpoint")
            trial[endpoint] = row
    points = {(h, 0, look) for h in (0, 1) for look in (29, 33, 49, 73)}
    points.update({(0, 1, 73), (1, 1, 73)})
    if not trials or any(set(v) != points for v in trials.values()):
        raise ValueError("need each paired control and both endings")
    if any((*k[:3], d) not in trials for k in trials for d in range(4)):
        raise ValueError("need all four delivery offsets")
    return trials


before, after = map(read, sys.argv[1:])
if before.keys() != after.keys():
    raise ValueError("use the same list of splits for each run")

print("schedule group version runs | sitting open without its original mark at each step")
print("                         | clip settled in-place same-box empty-gap")
for dense in (False, True):
    selected = [k for k in after if (k[2] == 8) == dense]
    extra = [k for k in selected if after[k][1, 0, 33]["split"]
             and not before[k][1, 0, 33]["split"]]
    for name, keys in (("all", selected), ("extra", extra), ("controls", selected)):
        for version, data in (("before", before), ("after", after)):
            counts = []
            for away, look in ((0, 29), (0, 33), (0, 49), (0, 73), (1, 73)):
                rows = [data[k][int(name != "controls"), away, look] for k in keys]
                if look >= 33 and any(row["open"] != "1" for row in rows):
                    raise ValueError("a sitting was still pending after delivery")
                counts.append(sum(r["open"] == "1" and r["drink"] == "0" for r in rows))
            print("dense" if dense else "scheduled", name, version, len(keys), *counts)
