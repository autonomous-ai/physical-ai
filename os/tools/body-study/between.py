"""Poses between the grid's points: the cloud's verdict against two quick checks.

Draws poses at random inside the swept range, checks each on the full CAD cloud (sweep.check, an
overlap below 0.3 mm), then counts what each quick check says: the spheres (spheres.py), and the
grid's cell, colliding when any of its 32 corners collides (as `pai-body`'s grid check reads it).
Usage: between.py cloud.npz lamp_mass_properties.json grid_urdf.json spheres.json OUT.json [N]"""
import itertools
import json
import multiprocessing as mp
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import spheres as sp  # noqa: E402
import sweep as s  # noqa: E402

OVERLAP_MM = 0.3


def cloud_gap(q):
    f = s.check(np.radians(np.array(q, float)))
    return min((c["min_mm"] for c in f), default=np.inf)


def init(cloud, props):
    s.setup(cloud, props)


if __name__ == "__main__":
    cloud, props, grid, spheres_path, out = sys.argv[1:6]
    n = int(sys.argv[6]) if len(sys.argv) > 6 else 2000
    g = json.load(open(grid))
    axes = [np.array(g["axes_deg"][j]) for j in s.JOINTS]
    hit = {tuple(h["q_deg"]) for h in g["with_any_gap_below_2mm"]
           if min(c["min_mm"] for c in h["contacts"]) < OVERLAP_MM}
    rng = np.random.default_rng(12464)
    poses = [[float(rng.uniform(a[0], a[-1])) for a in axes] for _ in range(n)]
    ctx = mp.get_context("fork")
    with ctx.Pool(16, initializer=init, initargs=(cloud, props)) as pool:
        gaps = pool.map(cloud_gap, poses, chunksize=20)
    sd = json.load(open(spheres_path))
    S = {l: [(np.array(v[:3]) * 1000, v[3] * 1000) for v in vs] for l, vs in sd["links"].items()}
    s.setup(cloud, props)

    def cell(q):
        ends = []
        for a, x in zip(axes, q):
            i = int(np.clip(np.searchsorted(a, x) - 1, 0, len(a) - 2))
            ends.append((a[i], a[i + 1]))
        return any(tuple(float(v) for v in c) in hit for c in itertools.product(*ends))

    rows = []
    for q, gap in zip(poses, gaps):
        rows.append({"q_deg": [round(v, 2) for v in q], "cloud_gap_mm": None if not np.isfinite(gap) else round(gap, 2),
                     "cloud": bool(gap < OVERLAP_MM), "spheres": bool(sp.gap_mm(q, S) < 0), "cell": cell(q)})
    summary = {"poses": n, "cloud_overlaps": sum(r["cloud"] for r in rows)}
    for k in ("spheres", "cell"):
        summary[k] = {"missed": sum(r["cloud"] and not r[k] for r in rows),
                      "refused_besides": sum(r[k] and not r["cloud"] for r in rows),
                      "refused_besides_clear_by_2mm": sum(r[k] and not r["cloud"] and (r["cloud_gap_mm"] is None)
                                                          for r in rows)}
    print(json.dumps(summary), flush=True)
    for r in rows:
        if r["cloud"] and not r["spheres"]:
            print("spheres missed", r, flush=True)
    json.dump({"summary": summary, "rows": rows}, open(out, "w"))
