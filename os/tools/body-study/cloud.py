"""Surface point clouds per URDF link from lamp.stp, in the base frame (mm).
Usage: cloud.py lamp.stp lamp_mass_properties.json OUT.npz SPACING_MM DEFLECTION_MM"""
import json
import sys

import numpy as np
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.BRep import BRep_Tool
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE
from OCP.TopoDS import TopoDS
from OCP.TopLoc import TopLoc_Location

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import stepmass as sm  # noqa: E402

step, props, out, spacing, defl = sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4]), float(sys.argv[5])
O = np.array(json.load(open(props))["urdf_fit"]["base_frame_origin_in_cad_mm"])

LINK_OF = [
    ("Lamp Final V1/Base (Y):1", "base"),
    ("Lamp Final V1/Swivel Part:1", "swivel"), ("Lamp Final V1/Servo:4", "swivel"),
    ("Lamp Final V1/Arm 1:1", "lower_arm"), ("Lamp Final V1/Bearing NSK 6804", "lower_arm"),
    ("Lamp Final V1/Arm 2:1", "upper_arm"), ("Lamp Final V1/Servo:5", "upper_arm"),
    ("Lamp Final V1/Servo:1", "upper_arm"), ("Lamp Final V1/Cap Servo:1", "upper_arm"),
    ("Lamp Final V1/Neck V2:1", "neck"), ("Lamp Final V1/Pat U Servo:1", "neck"),
    ("Lamp Final V1/Head:1", "head"),
]
PART_OF = [
    ("Part243", "base shell"), ("Nap_53", "base-cap/feet"), ("Button_50", "base button"),
    ("AXK4565", "yaw thrust bearing"), ("Base (1)_52/STS3215", "yaw servo"),
    ("Swivel Part", "swivel part"), ("Servo:4", "shoulder servo"),
    ("Arm 1", "arm-1"), ("Bearing NSK", "6804 bearing"),
    ("Arm 2", "arm-2"), ("Servo:5", "elbow servo"), ("Servo:1", "wrist servo"), ("Cap Servo", "cap-servo"),
    ("Neck V2", "neck"), ("Pat U Servo", "U bracket"),
    ("Head:1/Part6", "head shell"), ("Head:1/STS3215", "roll servo"), ("LED_32", "LED ring"),
]
# Inside the base shell, unreachable by any other link before the shell itself.
SKIP = ("orange pi", "RJ45", "Bus Servo Adapter", "PAM8610", "DC5525", "USB_C")


def dedupe(rows):
    keep = []
    for r in sorted(rows, key=lambda r: -r["vol"]):
        twin = any(np.linalg.norm(r["c"] - k["c"]) < 1.5 and abs(k["vol"] - r["vol"]) / k["vol"] < 0.2
                   and k["open"] and r["open"] for k in keep)
        if not twin:
            keep.append(r)
    return keep


from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp

comps = {}
for s in sm.read(step):
    if any(k in s["path"] for k in SKIP):
        continue
    g = GProp_GProps()
    BRepGProp.VolumeProperties_s(s["shape"], g)
    c = g.CentreOfMass()
    comps.setdefault(s["path"], []).append({"shape": s["shape"], "vol": g.Mass(), "c": np.array([c.X(), c.Y(), c.Z()]),
                                            "open": s.get("from_open_shell", False), "path": s["path"]})

rng = np.random.default_rng(0)
pts, link_idx, part_idx = [], [], []
links = ["base", "swivel", "lower_arm", "upper_arm", "neck", "head"]
parts = [p for _, p in PART_OF]
for path, rows in comps.items():
    link = next(l for f, l in LINK_OF if path.startswith(f))
    part = next((p for f, p in PART_OF if f in path), None)
    if part is None:
        raise SystemExit(f"unmapped {path}")
    for r in dedupe(rows):
        BRepMesh_IncrementalMesh(r["shape"], defl, False, 0.5, True)
        e = TopExp_Explorer(r["shape"], TopAbs_FACE)
        while e.More():
            face = TopoDS.Face(e.Current())
            loc = TopLoc_Location()
            tri = BRep_Tool.Triangulation_s(face, loc)
            e.Next()
            if tri is None:
                continue
            tr = loc.Transformation()
            nodes = np.array([[p.X(), p.Y(), p.Z()] for p in
                              (tri.Node(i).Transformed(tr) for i in range(1, tri.NbNodes() + 1))])
            T = np.array([tri.Triangle(i).Get() for i in range(1, tri.NbTriangles() + 1)]) - 1
            a, b, c = nodes[T[:, 0]], nodes[T[:, 1]], nodes[T[:, 2]]
            area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
            k = np.ceil(2 * area / spacing ** 2).astype(int)
            rep = np.repeat(np.arange(len(T)), k)
            u, v = rng.random(len(rep)), rng.random(len(rep))
            flip = u + v > 1
            u[flip], v[flip] = 1 - u[flip], 1 - v[flip]
            samp = a[rep] + u[:, None] * (b - a)[rep] + v[:, None] * (c - a)[rep]
            allp = np.vstack([nodes, samp]) - O
            pts.append(allp.astype(np.float32))
            link_idx.append(np.full(len(allp), links.index(link), np.int8))
            part_idx.append(np.full(len(allp), parts.index(part), np.int8))

P = np.vstack(pts)
L = np.concatenate(link_idx)
Q = np.concatenate(part_idx)
np.savez_compressed(out, points=P, link=L, part=Q, links=np.array(links), parts=np.array(parts))
for i, l in enumerate(links):
    m = L == i
    print(f"{l:10s} {m.sum():8d} pts  z[{P[m, 2].min():7.1f},{P[m, 2].max():7.1f}]")
