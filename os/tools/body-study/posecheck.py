"""The named poses (URDF degrees), each against the sweep: the smallest gap of each touching pair."""
import json, sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import sweep as s
s.setup(sys.argv[1], sys.argv[2])
P = json.load(open(sys.argv[3]))
out = {}
for name, q in P.items():
    f = s.check(np.radians(np.array([q[j] for j in s.JOINTS], float)))
    worst = min((c["min_mm"] for c in f), default=None)
    out[name] = dict(min_gap_mm=None if worst is None else round(float(worst), 2),
                     pairs=[f"{c['a']}-{c['b']} {c['min_mm']:.2f}" for c in sorted(f, key=lambda c: c['min_mm'])[:3]])
    print(f"{name:34s} {'clear (>2 mm)' if worst is None else f'{worst:6.2f} mm'}  {out[name]['pairs']}")
json.dump(out, open(sys.argv[4], "w"), indent=1)
