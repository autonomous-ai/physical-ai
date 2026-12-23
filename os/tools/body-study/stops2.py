"""Per-joint stops at three gap levels (2 mm, 1 mm, 0.3 mm = surfaces overlap), from two start poses.
Usage: stops2.py cloud.npz props.json OUT.json"""
import json
import multiprocessing as mp
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import sweep as s  # noqa: E402

LEVELS = [2.0, 1.0, 0.3]
STARTS = {"cad_pose": [0.0, 29.72, 25.36, -74.35, 0.0], "v1_centre_urdf": [0.0, 45.0, 77.4, 21.2, 11.6]}


def run(task):
    start, j, sgn = task
    q0 = np.array(STARTS[start], float)
    first = {lv: None for lv in LEVELS}
    for k in range(1, 91):  # 2 deg steps, up to 180 deg away
        q = q0.copy()
        q[j] += sgn * 2.0 * k
        found = s.check(np.radians(q))
        for lv in LEVELS:
            if first[lv] is None:
                hits = [c for c in found if c["min_mm"] < lv]
                if hits:
                    first[lv] = {"angle_deg": float(q[j]), "contacts": [
                        {kk: c[kk] for kk in ("a", "b", "min_mm", "n", "parts_a", "parts_b")} for c in hits]}
        if first[LEVELS[-1]] is not None:
            break
    return start, s.JOINTS[j], "+" if sgn > 0 else "-", first


if __name__ == "__main__":
    cloud, props, out = sys.argv[1:4]
    tasks = [(st, j, sg) for st in STARTS for j in range(5) for sg in (+1, -1)]
    if len(sys.argv) > 4:  # one task per process: python stops2.py ... TASK_INDEX
        s.setup(cloud, props)
        r = run(tasks[int(sys.argv[4])])
        json.dump(r, open(out, "w"))
        sys.exit(0)
    import glob
    res = [tuple(json.load(open(f))) for f in sorted(glob.glob(out + ".task*"))]
    result = {}
    for st, jn, sg, first in res:
        result.setdefault(st, {}).setdefault(jn, {})[sg] = first
        cells = []
        for lv in LEVELS:
            f = first.get(lv, first.get(str(lv)))
            if f is None:
                cells.append(f"<{lv}: none within 180")
            else:
                c = min(f["contacts"], key=lambda c: c["min_mm"])
                cells.append(f"<{lv}: {f['angle_deg']:.0f} {c['a']}[{','.join(c['parts_a'])}]x{c['b']}[{','.join(c['parts_b'])}]")
        print(f"{st:9s} {jn:12s} {sg}  " + " | ".join(cells), flush=True)
    json.dump({"levels_mm": LEVELS, "starts_deg": STARTS, "stops": result}, open(out, "w"), indent=1)
