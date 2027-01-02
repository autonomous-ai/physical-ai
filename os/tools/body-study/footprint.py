"""Downward-facing planar faces of STEP files, lowest first. Usage: footprint.py FILE.stp..."""
import sys

from OCP.STEPControl import STEPControl_Reader
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED, TopAbs_EDGE
from OCP.TopoDS import TopoDS
from OCP.BRepAdaptor import BRepAdaptor_Surface, BRepAdaptor_Curve
from OCP.GeomAbs import GeomAbs_Plane, GeomAbs_Circle, GeomAbs_Line
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib


def faces(path):
    r = STEPControl_Reader()
    r.ReadFile(path)
    r.TransferRoots()
    shape = r.OneShape()
    e = TopExp_Explorer(shape, TopAbs_FACE)
    while e.More():
        yield TopoDS.Face(e.Current())
        e.Next()


def edges_desc(face):
    out = []
    e = TopExp_Explorer(face, TopAbs_EDGE)
    while e.More():
        c = BRepAdaptor_Curve(TopoDS.Edge(e.Current()))
        if c.GetType() == GeomAbs_Circle:
            ci = c.Circle()
            p = ci.Location()
            out.append(f"circle r={ci.Radius():.2f} at ({p.X():.1f},{p.Y():.1f})")
        elif c.GetType() == GeomAbs_Line:
            a, b = c.Value(c.FirstParameter()), c.Value(c.LastParameter())
            out.append(f"line ({a.X():.1f},{a.Y():.1f})-({b.X():.1f},{b.Y():.1f})")
        else:
            out.append(f"curve type {c.GetType()}")
        e.Next()
    return out


for path in sys.argv[1:]:
    print("==", path)
    rows = []
    for f in faces(path):
        s = BRepAdaptor_Surface(f)
        if s.GetType() != GeomAbs_Plane:
            continue
        n = s.Plane().Axis().Direction()
        nz = n.Z() * (-1 if f.Orientation() == TopAbs_REVERSED else 1)
        if nz > -0.999:
            continue
        g = GProp_GProps()
        BRepGProp.SurfaceProperties_s(f, g)
        b = Bnd_Box()
        BRepBndLib.Add_s(f, b)
        z = s.Plane().Location().Z()
        rows.append((z, g.Mass(), (b.GetXMin(), b.GetYMin(), b.GetXMax(), b.GetYMax()), f))
    rows.sort(key=lambda r: r[0])
    for z, area, bb, f in rows[:12]:
        print(f"z={z:8.2f} area={area:9.1f} mm2 bbox x[{bb[0]:.1f},{bb[2]:.1f}] y[{bb[1]:.1f},{bb[3]:.1f}]")
        if area > 50:
            for d in sorted(set(edges_desc(f)))[:12]:
                print("     ", d)
