"""Combine parts_raw.json + lamp_raw.json + placements.json into per-part and per-URDF-link
mass properties. Usage: aggregate.py SCRATCH_DIR OUT.json"""
import json
import sys

import numpy as np

D = sys.argv[1]
parts = json.load(open(f"{D}/parts_raw.json"))
lamp = json.load(open(f"{D}/lamp_raw.json"))["lamp.stp"]
placements = {p["path"]: np.array(p["matrix"]) for p in json.load(open(f"{D}/placements.json"))["placements"]}

AL, PLA, STEEL, PCB = 2.70, 1.24, 7.85, 1.9  # g/cm3
SERVO_G = 55.0  # STS3215 datasheet weight (assumed, not measured here)

# Parts whose STEP has an outer body and a 0.2 mm inset copy: keep the outer (nominal).
CARRIER_FAMILY = ("arm-1", "arm-2", "swivel", "neck", "cap-servo")


def dedupe(rows):
    """Drop the inner of each outer/inset pair (same place, volume within 20 %)."""
    keep = []
    for r in sorted(rows, key=lambda r: -r["volume_mm3"]):
        c = np.array(r["centroid_mm"])
        twin = any(np.linalg.norm(c - np.array(k["centroid_mm"])) < 1.5
                   and abs(k["volume_mm3"] - r["volume_mm3"]) / k["volume_mm3"] < 0.2
                   and k.get("from_open_shell") and r.get("from_open_shell")
                   for k in keep)
        if not twin:
            keep.append(r)
        else:
            r["dropped_as_inset_copy"] = True
    return keep


def combine(items):
    """items: (mass_g, centroid_mm, inertia_about_own_centroid_g_mm2). Returns mass, com, inertia about com."""
    m = sum(i[0] for i in items)
    if m == 0:
        return 0.0, [0, 0, 0], np.zeros((3, 3))
    com = sum(i[0] * np.array(i[1]) for i in items) / m
    inertia = np.zeros((3, 3))
    for mi, ci, Ii in items:
        d = np.array(ci) - com
        inertia += Ii + mi * (np.dot(d, d) * np.eye(3) - np.outer(d, d))
    return m, com, inertia


# ---- 1. per part file ------------------------------------------------------
PLASTIC_GUESS = {"base", "base-cap", "button", "head-part1", "head-part2", "head-part3", "light-cover"}
part_out = {}
for fname, rows in parts.items():
    key = fname[:-4]
    kept = dedupe([dict(r) for r in rows])
    vol = sum(r["volume_mm3"] for r in kept)
    items = [(r["volume_mm3"], r["centroid_mm"], np.array(r["inertia_about_centroid_per_density_mm5"])) for r in kept]
    _, com, I_unit = combine(items)  # density 1 g/mm3 -> "mass" = volume
    lo = np.min([r["bbox_mm"][0] for r in kept], axis=0)
    hi = np.max([r["bbox_mm"][1] for r in kept], axis=0)
    inset = [r["volume_mm3"] for r in rows if r.get("dropped_as_inset_copy")]
    part_out[key] = {
        "solids_in_file": len(rows),
        "solids_used": len(kept),
        "volume_cm3": vol / 1000,
        "inset_copy_volume_cm3": sum(inset) / 1000 if inset else None,
        "centroid_mm": com.tolist(),
        "bbox_mm": [lo.tolist(), hi.tolist()],
        "inertia_about_centroid_per_density_mm5": I_unit.tolist(),
        "mass_g_al6061": vol / 1000 * AL,
        "mass_g_pla": vol / 1000 * PLA,
        "material_guess": "PLA (printed)" if key in PLASTIC_GUESS else "Al 6061 or PLA (servo carrier family; open)",
        "sewn_free_edges": [r.get("sewn_free_edges") for r in kept],
    }

# ---- 2. assembly: classify every solid -------------------------------------
LINK_OF = [
    ("Lamp Final V1/Base (Y):1", "base"),
    ("Lamp Final V1/Swivel Part:1", "swivel"), ("Lamp Final V1/Servo:4", "swivel"),
    ("Lamp Final V1/Arm 1:1", "lower_arm"), ("Lamp Final V1/Bearing NSK 6804", "lower_arm"),
    ("Lamp Final V1/Arm 2:1", "upper_arm"), ("Lamp Final V1/Servo:5", "upper_arm"),
    ("Lamp Final V1/Servo:1", "upper_arm"), ("Lamp Final V1/Cap Servo:1", "upper_arm"),
    ("Lamp Final V1/Neck V2:1", "neck"), ("Lamp Final V1/Pat U Servo:1", "neck"),
    ("Lamp Final V1/Head:1", "head"),
]
GROUP_OF = [  # (path fragment, group name, kind)
    ("Base (1)_52/Part243", "base shell (base.stp rev.)", "plastic"),
    ("Nap_53/Part53", "base-cap + 4 feet (Nap)", "plastic"),
    ("Cap Servo", "cap-servo", "carrier"),
    ("Pat U Servo", "U bracket (Pat U Servo)", "carrier"),
    ("STS3215", "STS3215 servo", "servo"),
    ("V1/Servo:", "STS3215 servo", "servo"),
    ("AXK4565", "AXK4565 thrust bearing", "steel"),
    ("Bearing NSK 6804", "NSK 6804 bearing", "steel"),
    ("Swivel Part", "swivel-part 1/2/3", "carrier"),
    ("Arm 1", "arm-1 part1/2", "carrier"),
    ("Arm 2", "arm-2 part1/2", "carrier"),
    ("Cap Servo", "cap-servo", "carrier"),
    ("Neck V2", "neck", "carrier"),
    ("Pat U Servo", "U bracket (Pat U Servo)", "carrier"),
    ("Head:1/Part6", "head part1/2/3 + light-cover", "plastic"),
    ("Button_50/Part42", "button cap", "plastic"),
    ("LED_32", "LED ring (electronics)", "pcb"),
]


def group(path):
    for frag, g, kind in GROUP_OF:
        if frag in path:
            return g, kind
    return "electronics: " + path.split("/")[3 if len(path.split("/")) > 3 else -1], "pcb"


asm = [dict(r) for r in lamp]
by_comp = {}
for r in asm:
    by_comp.setdefault(r["path"], []).append(r)
solids = []
for p, rows in by_comp.items():
    solids += dedupe(rows)

for r in solids:
    r["link"] = next(l for frag, l in LINK_OF if r["path"].startswith(frag))
    r["group"], r["kind"] = group(r["path"])

# servo models: effective density so each servo model weighs SERVO_G
servo_vol = {}
for r in solids:
    if r["kind"] == "servo":
        inst = r["path"].split("/")[1]
        if "Base (Y)" in r["path"]:
            inst = "base servo"
        elif "Head:1" in r["path"]:
            inst = "head servo"
        r["servo_instance"] = inst
        servo_vol[inst] = servo_vol.get(inst, 0) + r["volume_mm3"]


def density(r, scenario):
    k = r["kind"]
    if k == "servo":
        return SERVO_G / servo_vol[r["servo_instance"]] * 1000  # g/cm3
    if k == "steel":
        return STEEL
    if k == "pcb":
        return PCB
    if k == "plastic":
        return PLA
    return AL if scenario == "carriers_al" else PLA


SCEN = ["all_printed_pla", "carriers_al"]
# frame: URDF base origin = desk plane under the yaw axis
feet_z = min(r["bbox_mm"][0][2] for r in solids)
yaw_xy = None
for r in solids:
    if "AXK4565" in r["path"]:
        yaw_xy = r["centroid_mm"][:2]
        break
O = np.array([yaw_xy[0], yaw_xy[1], feet_z])

groups_out = {}
links_out = {s: {} for s in SCEN}
for s in SCEN:
    per_link = {}
    for r in solids:
        rho = density(r, s) / 1000  # g/mm3
        it = (rho * r["volume_mm3"], (np.array(r["centroid_mm"]) - O).tolist(),
              rho * np.array(r["inertia_about_centroid_per_density_mm5"]))
        per_link.setdefault(r["link"], []).append(it)
        gk = (r["link"], r["group"])
        g = groups_out.setdefault(gk, {"link": r["link"], "group": r["group"], "kind": r["kind"],
                                       "volume_cm3": 0.0, "n_solids": 0, "_items": []})
        if s == SCEN[0]:
            g["volume_cm3"] += r["volume_mm3"] / 1000
            g["n_solids"] += 1
            g["_items"].append((r["volume_mm3"], (np.array(r["centroid_mm"]) - O).tolist(), np.zeros((3, 3))))
        g.setdefault("mass_g", {}).setdefault(s, 0.0)
        g["mass_g"][s] += it[0]
    tot = []
    for link, items in per_link.items():
        m, com, I = combine(items)
        links_out[s][link] = {"mass_g": m, "com_mm_base_frame": com.tolist(),
                              "inertia_about_com_kg_m2_base_axes": (I * 1e-9).tolist()}
        tot += items
    m, com, I = combine(tot)
    links_out[s]["TOTAL_in_CAD"] = {"mass_g": m, "com_mm_base_frame": com.tolist()}
for g in groups_out.values():
    _, c, _ = combine(g.pop("_items"))
    g["centroid_mm_base_frame"] = c.tolist()

# ---- 3. joint frames seen in the CAD, URDF fit -----------------------------
def rot_y(a):
    c, s_ = np.cos(a), np.sin(a)
    return np.array([[c, 0, s_], [0, 1, 0], [-s_, 0, c]])


def rpy(r, p, y):
    cr, sr, cp, sp, cy, sy = np.cos(r), np.sin(r), np.cos(p), np.sin(p), np.cos(y), np.sin(y)
    Rx = np.array([[1, 0, 0], [0, cr, -sr], [0, sr, cr]])
    Ry = np.array([[cp, 0, sp], [0, 1, 0], [-sp, 0, cp]])
    Rz = np.array([[cy, -sy, 0], [sy, cy, 0], [0, 0, 1]])
    return Rz @ Ry @ Rx


def axis_rot(ax, q):
    ax = np.array(ax) / np.linalg.norm(ax)
    K = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
    return np.eye(3) + np.sin(q) * K + (1 - np.cos(q)) * K @ K


URDF = [  # name, xyz (mm), rpy, axis, child
    ("base_yaw", [0, 0, 49.5], [0, 0, 0], [0, 0, -1], "swivel"),
    ("base_pitch", [0, 0, 47.1], [0, -0.520108, 0], [0, 1, 0], "lower_arm"),
    ("elbow_pitch", [-94.8, 0, 98.6], [0, 0.472984, 0], [0, -1, 0], "upper_arm"),
    ("wrist_pitch", [70.6, 0, 68.4], [0, 0.459022, 0], [0, 1, 0], "neck"),
    ("wrist_roll", [37.7, 0, 41.5], [0.0960535, -0.00508842, 0.10577], [-0.672406, 0, -0.740182], "head"),
]


def fk(q):
    R, p = np.eye(3), np.zeros(3)
    frames = {"base": (R.copy(), p.copy())}
    for (name, xyz, ang, ax, child), qi in zip(URDF, q):
        p = p + R @ np.array(xyz, float)
        R = R @ rpy(*ang) @ axis_rot(ax, qi)
        frames[child] = (R.copy(), p.copy())
        frames[name] = (R.copy(), p.copy(), R @ (np.array(ax) / np.linalg.norm(ax)))
    return frames


# joint points measured in the CAD (base frame, mm)
def c_of(frag):
    rs = [r for r in solids if frag in r["path"]]
    v = sum(r["volume_mm3"] for r in rs)
    return sum(r["volume_mm3"] * np.array(r["centroid_mm"]) for r in rs) / v - O


R4 = placements["Lamp Final V1/Servo:4"]
shoulder = (c_of("Bearing NSK 6804:3") + c_of("Bearing NSK 6804:4")) / 2
elbow = (c_of("Bearing NSK 6804:1") + c_of("Bearing NSK 6804:2")) / 2
# wrist pitch: shoulder servo's shaft point carried into Servo:1's frame
loc = R4[:, :3].T @ (shoulder + O - R4[:, 3])
R1 = placements["Lamp Final V1/Servo:1"]
wrist = R1[:, :3] @ loc + R1[:, 3] - O
axes = json.load(open(f"{D}/placements.json"))["axes"]
head_horn = next(a for a in axes if "Head:1/STS3215" in a["path"] and "ac1" in a["path"])
roll_pt = np.array(head_horn["centroid_mm"]) - O
roll_dir = np.array(head_horn["principal_axes_cols"])[:, 2]
base_horn = next(a for a in axes if "Base (1)_52/STS3215" in a["path"] and "ac1" in a["path"])
yaw_dir = np.array(base_horn["principal_axes_cols"])[:, 2]


def resid(q):
    f = fk([0.0, q[0], q[1], q[2], 0.0])
    e = [f["upper_arm"][1] - elbow, f["neck"][1] - wrist]
    d = f["wrist_roll"][2]
    hp = f["head"][1] - roll_pt
    e.append(hp - np.dot(hp, roll_dir) * roll_dir)  # head joint origin distance to CAD roll line
    e.append(20 * np.cross(d, roll_dir))
    return np.concatenate(e)


q = np.array([0.52, 0.47, -0.46])
for _ in range(50):  # Gauss-Newton
    r0 = resid(q)
    J = np.array([(resid(q + dq) - r0) / 1e-6 for dq in np.eye(3) * 1e-6]).T
    q = q - np.linalg.lstsq(J, r0, rcond=None)[0]
f = fk([0.0, *q, 0.0])
fit = {
    "base_frame_origin_in_cad_mm": O.tolist(),
    "cad_joint_points_mm_base_frame": {"yaw_axis_dir": yaw_dir.tolist(), "shoulder": shoulder.tolist(),
                                       "elbow": elbow.tolist(), "wrist_pitch": wrist.tolist(),
                                       "roll_axis_point": roll_pt.tolist(), "roll_axis_dir": roll_dir.tolist()},
    "urdf_q_rad_fitted_for_cad_pose": {"base_yaw": 0.0, "base_pitch": q[0], "elbow_pitch": q[1], "wrist_pitch": q[2],
                                       "wrist_roll": "not determinable from CAD (assumed 0 below)"},
    "residuals_mm": {"shoulder": (f["lower_arm"][1] - shoulder).tolist(), "elbow": (f["upper_arm"][1] - elbow).tolist(),
                     "wrist": (f["neck"][1] - wrist).tolist(),
                     "roll_axis_angle_deg": float(np.degrees(np.arcsin(min(1, np.linalg.norm(np.cross(f["wrist_roll"][2], roll_dir))))))},
}
# per-link COM in its own URDF frame at the fitted pose
for s in SCEN:
    for link, v in links_out[s].items():
        if link in f and link != "TOTAL_in_CAD":
            R, p = f[link][0], f[link][1]
            v["com_m_link_frame_at_fitted_q"] = (R.T @ (np.array(v["com_mm_base_frame"]) - p) / 1000).tolist()
            Ib = np.array(v["inertia_about_com_kg_m2_base_axes"])
            v["inertia_about_com_kg_m2_link_axes"] = (R.T @ Ib @ R).tolist()

# ---- 4. footprint ------------------------------------------------------------
feet = [r for r in solids if "Nap_53/Part53" in r["path"] and r["volume_mm3"] < 5000]
feet_xy = [(np.array(r["centroid_mm"][:2]) - O[:2]).tolist() for r in feet]
base_sh = [r for r in solids if "Base (1)_52/Part243" in r["path"]]
bb_lo = np.min([r["bbox_mm"][0] for r in base_sh], axis=0) - O
bb_hi = np.max([r["bbox_mm"][1] for r in base_sh], axis=0) - O
footprint = {
    "contact": "4 feet (Part53 in the base-cap 'Nap' sub-assembly), ~11 mm dia, 6.5-6.6 mm tall, bottom pad ~8 mm across (26.5 mm2)",
    "feet_centres_mm_base_frame": feet_xy,
    "support_polygon": "square through the 4 foot centres, centred on the yaw axis",
    "base_outline_assembly_mm": {"x": [bb_lo[0], bb_hi[0]], "y": [bb_lo[1], bb_hi[1]], "z": [bb_lo[2], bb_hi[2]]},
    "base_outline_part_file": "rounded square 180 x 180 mm, corner R30, centred on part-file (12.5, 0); feet on a 150 x 150 mm square",
    "base_height_mm": {"desk_to_base_top": float(bb_hi[2]), "base_shell_only": float(bb_hi[2] - bb_lo[2])},
    "lean_model_footprint_today": "circle r = 100 mm (os/deploy/lamp-4ace/lean-first-software.json)",
}

servos = []
for inst in servo_vol:
    rs = [r for r in solids if r.get("servo_instance") == inst]
    v = sum(r["volume_mm3"] for r in rs)
    c = sum(r["volume_mm3"] * np.array(r["centroid_mm"]) for r in rs) / v - O
    servos.append((inst, rs[0]["link"], tuple(np.round(c, 1).tolist()), round(v / 1000, 2)))
out = {
    "method": "OpenCASCADE via cadquery-ocp 8.0.1.1.0 (Python 3.12.16, numpy 2.5.5); STEP read with STEPCAFControl (names, placements); open surface shells sewn (BRepBuilderAPI_Sewing, tol 0.01 mm) and closed into solids; BRepGProp volume properties; units mm.",
    "densities_g_cm3": {"al6061": AL, "pla": PLA, "steel_bearings": STEEL, "electronics_rough": PCB, "servo_each_g": SERVO_G},
    "part_files": part_out,
    "assembly_groups": [dict(v) for v in groups_out.values()],
    "assembly_links": links_out,
    "urdf_fit": fit,
    "footprint": footprint,
    "servos": [{"instance": s[0], "link": s[1], "centroid_mm_base_frame": list(s[2]), "cad_model_volume_cm3": s[3], "mass_g_assumed": SERVO_G} for s in servos],
}
json.dump(out, open(sys.argv[2], "w"), indent=1, default=float)

print("PART FILES (outer bodies; vol cm3, Al g, PLA g, centroid mm file frame, bbox size)")
for k, v in part_out.items():
    sz = np.array(v["bbox_mm"][1]) - np.array(v["bbox_mm"][0])
    print(f"  {k:18s} {v['volume_cm3']:8.2f} {v['mass_g_al6061']:7.1f} {v['mass_g_pla']:7.1f}  c=({v['centroid_mm'][0]:6.1f},{v['centroid_mm'][1]:6.1f},{v['centroid_mm'][2]:6.1f}) size={np.round(sz,1).tolist()} inset={v['inset_copy_volume_cm3']}")
print("ASSEMBLY GROUPS (base frame mm)")
for g in sorted(out["assembly_groups"], key=lambda g: (g["link"], -g["volume_cm3"])):
    c = g["centroid_mm_base_frame"]
    print(f"  {g['link']:10s} {g['group'][:40]:40s} V={g['volume_cm3']:8.2f} m_pla={g['mass_g']['all_printed_pla']:7.1f} m_al={g['mass_g']['carriers_al']:7.1f} c=({c[0]:6.1f},{c[1]:5.1f},{c[2]:6.1f})")
for s in SCEN:
    print("LINKS", s)
    for l, v in links_out[s].items():
        c = v["com_mm_base_frame"]
        cl = v.get("com_m_link_frame_at_fitted_q")
        print(f"  {l:13s} {v['mass_g']:7.1f} g  com_base=({c[0]:6.1f},{c[1]:5.1f},{c[2]:6.1f}) mm  com_link={np.round(np.array(cl)*1000,1).tolist() if cl else ''}")
print("FIT", json.dumps(fit["urdf_q_rad_fitted_for_cad_pose"], default=float), json.dumps(fit["residuals_mm"], default=lambda x: round(float(x), 2)))
print("JOINTS", json.dumps(fit["cad_joint_points_mm_base_frame"], default=lambda x: round(float(x), 3)))
print("FEET", np.round(feet_xy, 2).tolist(), "base bbox", np.round(bb_lo, 2).tolist(), np.round(bb_hi, 2).tolist())
print("SERVOS", servos)
