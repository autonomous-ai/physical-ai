"""Min gap (mm) between two links vs one joint angle, joint interface excluded as in sweep.py.
Usage: profile.py cloud.npz props.json A B JOINT_INDEX START_DEG(5, comma) FROM TO STEP"""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import sweep as s

cloud, props, a, b, j = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])
start = [float(x) for x in sys.argv[6].split(",")]
lo, hi, st = map(float, sys.argv[7:10])
s.setup(cloud, props)
s.CLEAR = 8.0  # wider search; baseline interface sets were built at 2 mm
for ang in np.arange(lo, hi + 1e-9, st):
    q = np.array(start); q[j] = ang
    fr, _ = s.fk(np.radians(q))
    Ra, ta = s.motion(fr, a); Rb, tb = s.motion(fr, b)
    R = Ra.T @ Rb; t = Ra.T @ (tb - ta)
    ia, ib, d = s.raw_contacts(a, b, R, t)
    if len(ib) and (a, b) in s.ADJ:
        pa, dd = s.D["axcad"][s.ADJ[(a, b)]]
        ra = s.cyl(s.D["pts"][b][ib] @ R.T + t, pa, dd)
        near, _ = s.D["base_ra"][(a, b)].query(ra, distance_upper_bound=2.0)
        keep = ~np.isfinite(near); ia, ib, d = ia[keep], ib[keep], d[keep]
    m = d.min() if len(d) else float("inf")
    parts = sorted({s.D["parts"][k] for k in np.unique(s.D["part"][b][ib[d < 2]])}) if len(d) else []
    print(f"{ang:7.1f} min_gap={m:5.2f} n<1mm={int((d<1).sum()):5d} n<2mm={int((d<2).sum()):5d} {parts}")
