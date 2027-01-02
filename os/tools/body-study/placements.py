"""Placement (accumulated location) of each assembly component down to DEPTH, and
principal axes of solids whose path matches a filter. Usage:
placements.py lamp.stp OUT.json DEPTH FILTER1,FILTER2,..."""
import json
import sys

import numpy as np
from OCP.TopLoc import TopLoc_Location
from OCP.TDF import TDF_Label
from OCP.OCP.collections import Sequence_TDF_Label
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import stepmass as sm  # noqa: E402

path, out_path, depth, filt = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4].split(",")

from OCP.STEPCAFControl import STEPCAFControl_Reader
from OCP.TDocStd import TDocStd_Document
from OCP.TCollection import TCollection_ExtendedString
from OCP.XCAFDoc import XCAFDoc_DocumentTool

doc = TDocStd_Document(TCollection_ExtendedString("doc"))
r = STEPCAFControl_Reader()
r.SetNameMode(True)
r.ReadFile(path)
r.Transfer(doc)
st = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())


def mat(loc):
    t = loc.Transformation()
    return [[t.Value(i, j) for j in range(1, 5)] for i in range(1, 4)]


out = {"placements": [], "axes": []}


def walk(label, loc, names):
    name = sm.label_name(label)
    if st.IsReference_s(label):
        ref = TDF_Label()
        st.GetReferredShape_s(label, ref)
        sub = loc.Multiplied(st.GetLocation_s(label))
        nm = names + [name or sm.label_name(ref)]
        if len(nm) <= depth:
            out["placements"].append({"path": "/".join(nm), "matrix": mat(sub)})
        walk(ref, sub, nm)
        return
    if st.IsAssembly_s(label):
        comps = Sequence_TDF_Label()
        st.GetComponents_s(label, comps, False)
        for i in range(1, comps.Length() + 1):
            walk(comps.Value(i), loc, names)
        return
    p = "/".join(names)
    if any(f in p for f in filt):
        shape = st.GetShape_s(label).Moved(loc)
        for k, (s, info) in enumerate(sm.solids_of(shape)):
            g = GProp_GProps()
            BRepGProp.VolumeProperties_s(s, g)
            c = g.CentreOfMass()
            m = g.MatrixOfInertia()
            I = np.array([[m.Value(i, j) for j in range(1, 4)] for i in range(1, 4)])
            w, v = np.linalg.eigh(I)
            out["axes"].append({"path": p, "solid": k, "volume_mm3": g.Mass(),
                                "centroid_mm": [c.X(), c.Y(), c.Z()],
                                "principal_moments": w.tolist(), "principal_axes_cols": v.tolist()})


roots = Sequence_TDF_Label()
st.GetFreeShapes(roots)
for i in range(1, roots.Length() + 1):
    walk(roots.Value(i), TopLoc_Location(), [sm.label_name(roots.Value(i))])
json.dump(out, open(out_path, "w"), indent=1)
for p in out["placements"]:
    m = np.array(p["matrix"])
    print(f"{p['path'][:70]:70s} t=({m[0,3]:8.2f},{m[1,3]:7.2f},{m[2,3]:7.2f}) R={np.round(m[:, :3], 3).tolist()}")
for a in out["axes"]:
    w = a["principal_moments"]
    v = np.array(a["principal_axes_cols"])
    # The symmetry axis of a disc/ring is the one with the unique (largest) moment.
    print(f"AX {a['path'][-45:]:45s} #{a['solid']} V={a['volume_mm3']/1000:.3f} c=({a['centroid_mm'][0]:.1f},{a['centroid_mm'][1]:.1f},{a['centroid_mm'][2]:.1f}) "
          f"moments={np.round(w, 0).tolist()} axis_max={np.round(v[:, 2], 3).tolist()} axis_min={np.round(v[:, 0], 3).tolist()}")
