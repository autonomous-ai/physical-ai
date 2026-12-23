"""Self-collision sweeps over the lamp's URDF joints using per-link surface clouds.
Usage: sweep.py cloud.npz lamp_mass_properties.json OUT.json [grid]"""
import itertools
import json
import multiprocessing as mp
import sys
import time

import numpy as np
from scipy.spatial import cKDTree

CLEAR = 2.0  # mm: nearest-sample distance below this counts as contact
LINKS = ["base", "swivel", "lower_arm", "upper_arm", "neck", "head"]
ADJ = {("base", "swivel"): "base_yaw", ("swivel", "lower_arm"): "base_pitch",
       ("lower_arm", "upper_arm"): "elbow_pitch", ("upper_arm", "neck"): "wrist_pitch",
       ("neck", "head"): "wrist_roll"}

URDF = [
    ("base_yaw", [0, 0, 49.5], [0, 0, 0], [0, 0, -1], "swivel"),
    ("base_pitch", [0, 0, 47.1], [0, -0.520108, 0], [0, 1, 0], "lower_arm"),
    ("elbow_pitch", [-94.8, 0, 98.6], [0, 0.472984, 0], [0, -1, 0], "upper_arm"),
    ("wrist_pitch", [70.6, 0, 68.4], [0, 0.459022, 0], [0, 1, 0], "neck"),
    ("wrist_roll", [37.7, 0, 41.5], [0.0960535, -0.00508842, 0.10577], [-0.672406, 0, -0.740182], "head"),
]
JOINTS = [j[0] for j in URDF]


def rpy(r, p, y):
    cr, sr, cp, sp, cy, sy = np.cos(r), np.sin(r), np.cos(p), np.sin(p), np.cos(y), np.sin(y)
    return (np.array([[cy, -sy, 0], [sy, cy, 0], [0, 0, 1]]) @ np.array([[cp, 0, sp], [0, 1, 0], [-sp, 0, cp]])
            @ np.array([[1, 0, 0], [0, cr, -sr], [0, sr, cr]]))


def axis_rot(ax, q):
    ax = np.array(ax, float) / np.linalg.norm(ax)
    K = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
    return np.eye(3) + np.sin(q) * K + (1 - np.cos(q)) * K @ K


def fk(q):
    R, p = np.eye(3), np.zeros(3)
    fr = {"base": (R, p)}
    ax = {}
    for (name, xyz, ang, a, child), qi in zip(URDF, q):
        p = p + R @ np.array(xyz, float)
        R0 = R @ rpy(*ang)
        ax[name] = (p.copy(), R0 @ (np.array(a, float) / np.linalg.norm(a)))
        R = R0 @ axis_rot(a, qi)
        fr[child] = (R.copy(), p.copy())
    return fr, ax


D = {}


def setup(cloud, props):
    z = np.load(cloud)
    P, L, Q = z["points"].astype(np.float64), z["link"], z["part"]
    D["parts"] = list(z["parts"])
    fit = json.load(open(props))["urdf_fit"]["urdf_q_rad_fitted_for_cad_pose"]
    D["qcad"] = np.array([0.0, fit["base_pitch"], fit["elbow_pitch"], fit["wrist_pitch"], 0.0])
    D["frcad"], D["axcad"] = fk(D["qcad"])
    D["pts"], D["part"], D["tree"], D["box"] = {}, {}, {}, {}
    for i, l in enumerate(LINKS):
        m = L == i
        D["pts"][l], D["part"][l] = P[m], Q[m]
        D["tree"][l] = cKDTree(P[m])
        D["box"][l] = (P[m].min(0), P[m].max(0))
    # baseline joint interfaces of adjacent pairs at the CAD pose, as (r, axial) about the joint axis
    D["base_ra"] = {}
    for (a, b), j in ADJ.items():
        hits = raw_contacts(a, b, np.eye(3), np.zeros(3))
        pa, d = D["axcad"][j]
        ra = cyl(D["pts"][b][hits[1]], pa, d)
        D["base_ra"][(a, b)] = cKDTree(ra) if len(ra) else None


def cyl(x, p, d):
    v = x - p
    a = v @ d
    r = np.linalg.norm(v - np.outer(a, d), axis=1)
    return np.column_stack([r, a])


def motion(fr, l):
    """Map from the CAD-pose position of link l's points to their position at fr."""
    Rq, pq = fr[l]
    Rc, pc = D["frcad"][l]
    R = Rq @ Rc.T
    return R, pq - R @ pc


def raw_contacts(a, b, R, t):
    """Points of b (moved by R,t into a's CAD frame) within CLEAR of a. Returns (idx_a, idx_b, dist)."""
    lo, hi = D["box"][a]
    blo, bhi = D["box"][b]
    corners = np.array(list(itertools.product(*zip(blo, bhi)))) @ R.T + t
    if np.any(corners.min(0) > hi + CLEAR) or np.any(corners.max(0) < lo - CLEAR):
        return np.array([], int), np.array([], int), np.array([])
    X = D["pts"][b] @ R.T + t
    sel = np.nonzero(np.all((X > lo - CLEAR) & (X < hi + CLEAR), axis=1))[0]
    if not len(sel):
        return np.array([], int), np.array([], int), np.array([])
    d, ia = D["tree"][a].query(X[sel], distance_upper_bound=CLEAR)
    ok = np.isfinite(d)
    return ia[ok], sel[ok], d[ok]


def check(q):
    fr, _ = fk(q)
    M = {l: motion(fr, l) for l in LINKS}
    found = []
    for i, a in enumerate(LINKS):
        for b in LINKS[i + 1:]:
            Ra, ta = M[a]
            Rb, tb = M[b]
            R = Ra.T @ Rb
            t = Ra.T @ (tb - ta)
            ia, ib, d = raw_contacts(a, b, R, t)
            if len(ib) and (a, b) in ADJ:
                tree = D["base_ra"][(a, b)]
                if tree is not None:
                    pa, dd = D["axcad"][ADJ[(a, b)]]
                    ra = cyl(D["pts"][b][ib] @ R.T + t, pa, dd)
                    near, _ = tree.query(ra, distance_upper_bound=CLEAR)
                    keep = ~np.isfinite(near)
                    ia, ib, d = ia[keep], ib[keep], d[keep]
            if len(ib):
                pa_ = sorted({D["parts"][k] for k in np.unique(D["part"][a][ia])})
                pb_ = sorted({D["parts"][k] for k in np.unique(D["part"][b][ib])})
                found.append({"a": a, "b": b, "n": int(len(ib)), "min_mm": float(d.min()), "parts_a": pa_, "parts_b": pb_})
    for l in LINKS[1:]:
        R, t = M[l]
        z = (D["pts"][l] @ R.T + t)[:, 2]
        if z.min() < CLEAR:
            m = z < CLEAR
            found.append({"a": "desk", "b": l, "n": int(m.sum()), "min_mm": float(z.min()),
                          "parts_a": ["desk z=0"], "parts_b": sorted({D["parts"][k] for k in np.unique(D["part"][l][m])})})
    return found


def sweep(start_deg, j, step=2.0, limit=180.0):
    out = {}
    for sgn in (+1, -1):
        hit = None
        k = 1
        while k * step <= limit:
            q = np.radians(np.array(start_deg, float))
            q[j] += sgn * np.radians(k * step)
            f = check(q)
            if f:
                hit = {"angle_deg": float(np.degrees(q[j])), "contacts": f}
                break
            k += 1
        out["+" if sgn > 0 else "-"] = hit or {"angle_deg": None, "free_through_deg": float(np.degrees(np.radians(start_deg[j]) + sgn * np.radians(limit)))}
    return out


def grid_one(qdeg):
    return list(qdeg), check(np.radians(np.array(qdeg, float)))


def init_worker(cloud, props):
    setup(cloud, props)


def summ(f):
    return "; ".join(f"{c['a']}[{','.join(c['parts_a'])}] x {c['b']}[{','.join(c['parts_b'])}] n={c['n']} d={c['min_mm']:.1f}" for c in f)


if __name__ == "__main__":
    cloud, props, out_path = sys.argv[1:4]
    setup(cloud, props)
    result = {"clearance_mm": CLEAR, "cloud": cloud}
    qcad_deg = np.degrees(D["qcad"]).round(2).tolist()
    starts = {"cad_pose": qcad_deg, "v1_centre": [0, 25, 43, 30, 10]}
    t0 = time.time()
    result["start_pose_contacts"] = {k: check(np.radians(np.array(v, float))) for k, v in starts.items()}
    for k, v in result["start_pose_contacts"].items():
        print("START", k, starts[k], summ(v) or "clear", flush=True)
    result["stops"] = {}
    for k, v in starts.items():
        for j, name in enumerate(JOINTS):
            r = sweep(v, j, limit=180.0)
            result["stops"].setdefault(k, {})[name] = r
            for s in "+-":
                h = r[s]
                print(f"STOP {k:10s} {name:12s} {s} " + (f"{h['angle_deg']:7.1f}  {summ(h['contacts'])}" if h.get("angle_deg") is not None else f"free to {h['free_through_deg']:.0f}"), flush=True)
    print(f"sweeps took {time.time() - t0:.0f} s", flush=True)
    json.dump(result, open(out_path, "w"), indent=1)
    if len(sys.argv) > 4 and sys.argv[4] == "grid":
        def rng(a, b, s):
            v = list(np.arange(a, b + 1e-9, s))
            if abs(v[-1] - b) > 1e-6:
                v.append(b)
            return [float(x) for x in v]
        axes = [rng(-105, 105, 35), rng(-2, 67, 10), rng(-11, 77, 10), rng(-89, 57, 15), rng(-60, 60, 30)]
        combos = list(itertools.product(*axes))
        print("grid", [len(a) for a in axes], len(combos), flush=True)
        t0 = time.time()
        ctx = mp.get_context("fork")
        with ctx.Pool(20) as pool:
            res = pool.map(grid_one, combos, chunksize=50)
        bad = [(q, f) for q, f in res if f]
        result["grid"] = {"axes_deg": dict(zip(JOINTS, axes)), "n": len(combos), "n_colliding": len(bad),
                          "colliding": [{"q_deg": q, "contacts": f} for q, f in bad]}
        json.dump(result, open(out_path, "w"), indent=1)
        print(f"grid took {time.time() - t0:.0f} s; colliding {len(bad)} / {len(combos)}", flush=True)
