"""Print the assembly solids grouped by path prefix. Usage: tree.py lamp_raw.json DEPTH"""
import json
import sys
from collections import defaultdict

rows = json.load(open(sys.argv[1]))["lamp.stp"]
depth = int(sys.argv[2])
groups = defaultdict(list)
for r in rows:
    key = "/".join(r["path"].split("/")[:depth])
    groups[key].append(r)
for key, rs in sorted(groups.items(), key=lambda kv: -sum(r["volume_mm3"] for r in kv[1])):
    v = sum(r["volume_mm3"] for r in rs)
    c = [sum(r["volume_mm3"] * r["centroid_mm"][i] for r in rs) / v if v else 0 for i in range(3)]
    lo = [min(r["bbox_mm"][0][i] for r in rs) for i in range(3)]
    hi = [max(r["bbox_mm"][1][i] for r in rs) for i in range(3)]
    shells = sum(1 for r in rs if r.get("from_open_shell"))
    print(f"{v/1000:9.3f} cm3 n={len(rs):3d} sh={shells:2d} c=({c[0]:7.1f},{c[1]:7.1f},{c[2]:7.1f}) "
          f"x[{lo[0]:6.1f},{hi[0]:6.1f}] y[{lo[1]:6.1f},{hi[1]:6.1f}] z[{lo[2]:6.1f},{hi[2]:6.1f}]  {key}")
