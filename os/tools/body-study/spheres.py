"""Spheres that cover each link's CAD surface cloud, for a quick self-collision check on the lamp.

Each link's cloud is clustered (k-means) in the link's own URDF frame, and each cluster becomes a
sphere at its centre, its radius the farthest point in it: every surface point lies inside a sphere.
The spheres are then checked against the cloud sweep's grid (grid2.py): a pose the cloud finds closer
than 0.3 mm must be refused by the spheres too, and the extra refusals are counted.

Usage: spheres.py cloud.npz lamp_mass_properties.json grid_urdf.json OUT.json [K]"""
import json
import sys

import numpy as np
from scipy.cluster.vq import kmeans2

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import sweep as s  # noqa: E402

# Pairs the check tests: the head and the neck against every link that is not next to them, and
# the upper arm against the base and the swivel; each moving link against the desk.
# The head never meets the upper arm in the cloud sweep (it turns on the neck, past the arm's
# end), and spheres at the wrist would always touch, so that pair is left out.
PAIRS = [("head", b) for b in ("base", "swivel", "lower_arm")] + \
        [("neck", b) for b in ("base", "swivel", "lower_arm")] + \
        [("upper_arm", b) for b in ("base", "swivel")]
DESK = ["lower_arm", "upper_arm", "neck", "head"]
SLACK_M = 0.001  # the cloud's 1 mm sampling: a sphere grows by this much


def fit(points, k, seed=7):
    rng = np.random.default_rng(seed)
    centres, label = kmeans2(points, k, minit="++", seed=rng)
    out = []
    for i in range(k):
        member = points[label == i]
        if not len(member):
            continue
        c = member.mean(0)
        r = np.linalg.norm(member - c, axis=1).max()
        out.append((c, r))
    return out


def link_points():
    out = {}
    for l in s.LINKS:
        Rc, pc = s.D["frcad"][l]
        out[l] = (s.D["pts"][l] - pc) @ Rc  # into the link's own frame, mm
    return out


def world(fr, spheres):
    out = {}
    for l, ss in spheres.items():
        R, p = fr[l]
        out[l] = (np.array([c for c, _ in ss]) @ R.T + p, np.array([r for _, r in ss]))
    return out


def gap_mm(q_deg, spheres):
    fr, _ = s.fk(np.radians(np.array(q_deg, float)))
    w = world(fr, spheres)
    worst = np.inf
    for a, b in PAIRS:
        ca, ra = w[a]
        cb, rb = w[b]
        d = np.linalg.norm(ca[:, None, :] - cb[None, :, :], axis=2) - ra[:, None] - rb[None, :]
        worst = min(worst, d.min())
    for l in DESK:
        c, r = w[l]
        worst = min(worst, (c[:, 2] - r).min())
    return worst


if __name__ == "__main__":
    cloud, props, grid, out = sys.argv[1:5]
    k = int(sys.argv[5]) if len(sys.argv) > 5 else 24
    s.setup(cloud, props)
    pts = link_points()
    spheres = {l: [(c, r + SLACK_M * 1000) for c, r in fit(pts[l], k)] for l in s.LINKS if l != "base"}
    # The base is a block on the desk: its spheres too, so the head is kept off it.
    spheres["base"] = [(c, r + SLACK_M * 1000) for c, r in fit(pts["base"], k)]
    g = json.load(open(grid))
    axes = g["axes_deg"]
    import itertools
    poses = [list(c) for c in itertools.product(*[axes[j] for j in s.JOINTS])]
    hit = {}
    for h in g["with_any_gap_below_2mm"]:
        hit[tuple(h["q_deg"])] = min(c["min_mm"] for c in h["contacts"])
    missed, extra, both, extra_near = [], 0, 0, 0
    for q in poses:
        gap = gap_mm(q, spheres)
        cloud_hit = hit.get(tuple(q), np.inf) < 0.3
        if cloud_hit and gap >= 0:
            missed.append((q, gap, hit[tuple(q)]))
        elif cloud_hit:
            both += 1
        elif gap < 0:
            extra += 1
            extra_near += hit.get(tuple(q), np.inf) < 2.0
    near = sum(1 for q in poses if hit.get(tuple(q), np.inf) < 2.0)
    print(f"(the cloud finds {near} poses closer than 2 mm)", flush=True)
    print(f"K={k} poses {len(poses)}: cloud overlaps {both + len(missed)}, spheres catch {both}, "
          f"miss {len(missed)}, refuse besides {extra} ({100 * extra / len(poses):.1f}%), "
          f"{extra_near} of them closer than 2 mm in the cloud", flush=True)
    for m in missed[:10]:
        print("  missed", m)
    json.dump({
        "about": "Spheres covering each link's CAD surface cloud, in the link's URDF frame (metres); "
                 "made by os/tools/body-study/spheres.py from the cloud the collision sweep uses.",
        "k": k, "slack_m": SLACK_M,
        "pairs": PAIRS, "desk": DESK,
        "grid": {"poses": len(poses), "cloud_overlaps": both + len(missed), "missed": len(missed),
                 "refused_besides": extra, "refused_besides_within_2mm": int(extra_near)},
        "links": {l: [[*(np.asarray(c) / 1000).round(5).tolist(), round(r / 1000, 5)] for c, r in ss]
                  for l, ss in spheres.items()},
    }, open(out, "w"), indent=1)
