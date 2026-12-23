"""Mass properties of STEP files via OCCT (OCP). Usage: stepmass.py OUT.json FILE.stp...

Reads each file with the XCAF reader (names, assembly tree, locations), and for
every solid reports volume, centroid, bounding box and the inertia tensor about
the centroid per unit density (mm^5, i.e. integral of r^2 dV), all in the
file's own frame after the reader's unit conversion to mm.
"""
import json
import sys

from OCP.STEPCAFControl import STEPCAFControl_Reader
from OCP.TDocStd import TDocStd_Document
from OCP.TCollection import TCollection_ExtendedString
from OCP.XCAFDoc import XCAFDoc_DocumentTool
from OCP.TDF import TDF_Label
from OCP.OCP.collections import Sequence_TDF_Label as TDF_LabelSequence
from OCP.TDataStd import TDataStd_Name
from OCP.IFSelect import IFSelect_RetDone
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID, TopAbs_SHELL
from OCP.TopoDS import TopoDS
from OCP.TopLoc import TopLoc_Location
from OCP.BRepCheck import BRepCheck_Analyzer


def label_name(label):
    attr = TDataStd_Name()
    if label.FindAttribute(TDataStd_Name.GetID_s(), attr):
        return attr.Get().ToExtString()
    return ""


def props(shape):
    g = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, g)
    c = g.CentreOfMass()
    m = g.MatrixOfInertia()  # about centre of mass, per unit density
    inertia = [[m.Value(i, j) for j in range(1, 4)] for i in range(1, 4)]
    box = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, box, False, False)
    xmin, ymin, zmin = box.GetXMin(), box.GetYMin(), box.GetZMin()
    xmax, ymax, zmax = box.GetXMax(), box.GetYMax(), box.GetZMax()
    return {
        "volume_mm3": g.Mass(),
        "centroid_mm": [c.X(), c.Y(), c.Z()],
        "bbox_mm": [[xmin, ymin, zmin], [xmax, ymax, zmax]],
        "inertia_about_centroid_per_density_mm5": inertia,
        "valid": bool(BRepCheck_Analyzer(shape).IsValid()),
    }


def free_edges(shape):
    from OCP.ShapeAnalysis import ShapeAnalysis_FreeBounds
    from OCP.TopAbs import TopAbs_EDGE
    fb = ShapeAnalysis_FreeBounds(shape, 1e-3, False, False)
    n = 0
    for comp in (fb.GetClosedWires(), fb.GetOpenWires()):
        e = TopExp_Explorer(comp, TopAbs_EDGE)
        while e.More():
            n += 1
            e.Next()
    return n


def shell_to_solid(shell, tol=0.01):
    """Sew an open shell (surface model) and close it into a solid."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing, BRepBuilderAPI_MakeSolid
    from OCP.ShapeFix import ShapeFix_Solid
    sew = BRepBuilderAPI_Sewing(tol)
    sew.Add(shell)
    sew.Perform()
    sewn = sew.SewedShape()
    fe = free_edges(sewn)
    mk = BRepBuilderAPI_MakeSolid()
    e = TopExp_Explorer(sewn, TopAbs_SHELL)
    nsh = 0
    while e.More():
        mk.Add(TopoDS.Shell(e.Current()))
        nsh += 1
        e.Next()
    solid = mk.Solid()
    fix = ShapeFix_Solid(solid)
    fix.Perform()
    solid = fix.Solid()
    g = GProp_GProps()
    BRepGProp.VolumeProperties_s(solid, g)
    if g.Mass() < 0:
        solid.Reverse()
    return solid, {"from_open_shell": True, "sewn_free_edges": fe, "sewn_shells": nsh, "sew_tol_mm": tol}


def solids_of(shape):
    out = []
    exp = TopExp_Explorer(shape, TopAbs_SOLID)
    while exp.More():
        out.append((TopoDS.Solid(exp.Current()), {"from_open_shell": False}))
        exp.Next()
    exp = TopExp_Explorer(shape, TopAbs_SHELL, TopAbs_SOLID)
    while exp.More():
        out.append(shell_to_solid(exp.Current()))
        exp.Next()
    return out


def walk(st, label, loc, path, out):
    """Depth-first over the assembly; leaf shapes get placed by accumulated loc."""
    name = label_name(label)
    if st.IsReference_s(label):
        ref = TDF_Label()
        st.GetReferredShape_s(label, ref)
        sub_loc = loc.Multiplied(st.GetLocation_s(label))
        walk(st, ref, sub_loc, path + [name or label_name(ref)], out)
        return
    if st.IsAssembly_s(label):
        comps = TDF_LabelSequence()
        st.GetComponents_s(label, comps, False)
        for i in range(1, comps.Length() + 1):
            walk(st, comps.Value(i), loc, path, out)
        return
    shape = st.GetShape_s(label)
    placed = shape.Moved(loc)
    for k, (s, info) in enumerate(solids_of(placed)):
        row = {"path": "/".join(p for p in path if p) or name, "solid_index": k, "shape_name": name, "shape": s}
        row.update(info)
        out.append(row)


def read(path):
    doc = TDocStd_Document(TCollection_ExtendedString("doc"))
    r = STEPCAFControl_Reader()
    r.SetNameMode(True)
    r.SetColorMode(True)
    if r.ReadFile(path) != IFSelect_RetDone:
        raise RuntimeError(f"read failed: {path}")
    r.Transfer(doc)
    st = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())
    roots = TDF_LabelSequence()
    st.GetFreeShapes(roots)
    out = []
    for i in range(1, roots.Length() + 1):
        lab = roots.Value(i)
        walk(st, lab, TopLoc_Location(), [label_name(lab)], out)
    return out


def main():
    out_path, files = sys.argv[1], sys.argv[2:]
    result = {}
    for f in files:
        solids = read(f)
        rows = []
        for s in solids:
            p = props(s["shape"])
            p.update({k: v for k, v in s.items() if k != "shape"})
            rows.append(p)
        result[f.rsplit("/", 1)[-1]] = rows
        tot = sum(r["volume_mm3"] for r in rows)
        print(f"{f.rsplit('/',1)[-1]}: {len(rows)} solids, {tot/1000:.3f} cm3", flush=True)
    with open(out_path, "w") as fh:
        json.dump(result, fh, indent=1)


if __name__ == "__main__":
    main()
