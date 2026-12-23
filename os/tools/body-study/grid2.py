"""Joint grid over v1's clamp in URDF degrees; per config, per pair, min gap (mm, searched to 2 mm).
Usage: grid2.py cloud.npz props.json OUT.json"""
import itertools
import json
import multiprocessing as mp
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import sweep as s  # noqa: E402

CLAMP = {"base_yaw": (-112, 112, 37), "base_pitch": (-3.6, 120.6, 18), "elbow_pitch": (-19.8, 138.6, 18),
         "wrist_pitch": (-62.9, 40.3, 15), "wrist_roll": (-69, 69, 34.5)}


def axis(lo, hi, step):
    n = int(round((hi - lo) / step)) + 1
    return [round(float(x), 2) for x in np.linspace(lo, hi, n)]


def one(q):
    f = s.check(np.radians(np.array(q, float)))
    return q, [{k: c[k] for k in ("a", "b", "min_mm", "n", "parts_a", "parts_b")} for c in f]


if __name__ == "__main__":
    cloud, props, out = sys.argv[1:4]
    axes = [axis(*CLAMP[j]) for j in s.JOINTS]
    combos = [list(c) for c in itertools.product(*axes)]
    if len(sys.argv) > 4:  # chunk K of N per process
        k, n = map(int, sys.argv[4].split("/"))
        s.setup(cloud, props)
        json.dump([one(c) for c in combos[k::n]], open(f"{out}.chunk{k:02d}", "w"))
        sys.exit(0)
    import glob
    res = [tuple(r) for f in sorted(glob.glob(out + ".chunk*")) for r in json.load(open(f))]
    print("axes", axes, len(combos), "results", len(res), flush=True)
    hits = [{"q_deg": q, "contacts": f} for q, f in res if f]
    json.dump({"axes_deg": dict(zip(s.JOINTS, axes)), "n": len(combos), "clearance_search_mm": 2.0,
               "with_any_gap_below_2mm": hits}, open(out, "w"), indent=1)
    for lv in (2.0, 1.0, 0.3):
        n = sum(1 for h in hits if any(c["min_mm"] < lv for c in h["contacts"]))
        print(f"gap<{lv}: {n} / {len(combos)}", flush=True)
