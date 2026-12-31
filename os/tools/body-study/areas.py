"""Area and volume of every shell in part files: checks the outer/inner offset pair. Usage: areas.py FILE.stp..."""
import sys
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import stepmass as sm
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
for f in sys.argv[1:]:
    rows = []
    for s in sm.read(f):
        g = GProp_GProps(); BRepGProp.SurfaceProperties_s(s["shape"], g); a = g.Mass()
        v = GProp_GProps(); BRepGProp.VolumeProperties_s(s["shape"], v)
        rows.append((v.Mass(), a, s.get("sewn_free_edges")))
    out = " | ".join(f"V={v/1000:.2f}cm3 A={a/100:.1f}cm2 t~2V/A={2*v/a:.2f}mm fe={fe}" for v, a, fe in rows)
    extra = ""
    if len(rows) == 2 and abs(rows[0][1] - rows[1][1]) / rows[0][1] < 0.2:
        (v0, a0, _), (v1, a1, _) = rows
        extra = f"  dV={(v0-v1)/1000:.2f} vs 0.2mm*A={0.2*(a0+a1)/2/1000:.2f}"
    print(f"{f.rsplit('/',1)[-1]:22s} {out}{extra}")
