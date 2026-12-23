"""The whole-arm aim (`pai-body`'s aim.rs) checked against the study's limits.

Reads the looks and frames `aimcheck` printed (the aim's counts for each look, and every frame of its
move from the stand, with pai-lean's tipping and joint loads on the two mass cases), and checks each
frame for the lamp meeting itself or the desk on the full CAD cloud (sweep.check, an overlap below
0.3 mm), then sums it all up against the servo's limits.
Usage: aimcheck.py cloud.npz lamp_mass_properties.json aim_looks.json OUT.json"""
import json
import multiprocessing as mp
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import sweep as s  # noqa: E402

# Counts to URDF degrees: (count - 2048) * 360 / 4096 - zero, by servo ID 1..5 (base yaw, shoulder,
# elbow, head roll, head pitch); the zeros are lean-first-software.json's, the body model aim.rs uses.
ZERO_RAD = [0.01994175, -0.00076699, -0.00076699, -0.169504877, 0.336708783]
OVERLAP_MM = 0.3
# STS3215 (C018, 12 V): rated 0.98 N·m, stall 2.94 N·m, about 270°/s (0.222 s per 60°); the
# acceleration register's 150, the study's ceiling for the base pitch without the plate, is about 23 rad/s².
RATED_NM, STALL_NM, FASTEST_RAD_S, ACCEL_150_RAD_S2 = 0.98, 2.94, np.radians(270), 23.0


def urdf_deg(counts):
    c = np.array(counts, float)
    q = np.degrees((c - 2048) * 2 * np.pi / 4096 - np.array(ZERO_RAD))
    return [q[0], q[1], q[2], q[4], q[3]]  # base_yaw, base_pitch, elbow_pitch, wrist_pitch, wrist_roll


def gap(counts):
    f = s.check(np.radians(np.array(urdf_deg(counts), float)))
    if not f:
        return None
    worst = min(f, key=lambda c: c["min_mm"])
    return [worst["min_mm"], worst["a"], worst["b"]]


def init(cloud, props):
    s.setup(cloud, props)


if __name__ == "__main__":
    cloud, props, looks_path, out = sys.argv[1:5]
    looks = json.load(open(looks_path))
    unique = sorted({tuple(round(v) for v in f) for x in looks for f in x["frames"]} |
                    {tuple(x["counts"]) for x in looks})
    with mp.get_context("fork").Pool(16, initializer=init, initargs=(cloud, props)) as pool:
        gaps = dict(zip(unique, pool.map(gap, unique, chunksize=20)))
    rows = []
    for x in looks:
        aim_gap = gaps[tuple(x["counts"])]
        frames = [gaps[tuple(round(v) for v in f)] for f in x["frames"]]
        hits = [i for i, g in enumerate(frames) if g and g[0] < OVERLAP_MM]
        m0, m1 = x["models"]
        rows.append({
            "name": x["name"], "look": x["look"], "counts": x["counts"], "off_deg": round(x["off_deg"], 2),
            "aim_contact": aim_gap if aim_gap and aim_gap[0] < OVERLAP_MM else None,
            "aim_near_mm": aim_gap[0] if aim_gap else None,
            "frames": len(frames), "frames_colliding": len(hits),
            "first_colliding": frames[hits[0]] if hits else None,
            "still_clear_mm": [round(m0["still_clear_mm"], 1), round(m1["still_clear_mm"], 1)],
            "moving_clear_mm": [round(m0["moving_clear_mm"], 1), round(m1["moving_clear_mm"], 1)],
            "hold_nm": [round(max(m0["hold_nm"]), 2), round(max(m1["hold_nm"]), 2)],
            "hold_joint": int(np.argmax(m1["hold_nm"])) + 1,
            "peak_nm": [round(max(m0["peak_nm"]), 2), round(max(m1["peak_nm"]), 2)],
            "peak_speed_rad_s": round(max(m0["peak_speed_rad_s"]), 2),
            "peak_accel_rad_s2": round(max(m0["peak_accel_rad_s2"]), 2),
        })
    summary = {
        "looks": len(rows), "unique_poses_checked": len(unique),
        "aim_pose_colliding": sum(r["aim_contact"] is not None for r in rows),
        "aim_pose_within_2mm": sum(r["aim_near_mm"] is not None for r in rows),
        "moves_with_a_colliding_frame": sum(r["frames_colliding"] > 0 for r in rows),
        "worst_still_clear_mm": [min(r["still_clear_mm"][i] for r in rows) for i in (0, 1)],
        "worst_moving_clear_mm": [min(r["moving_clear_mm"][i] for r in rows) for i in (0, 1)],
        "most_hold_nm": [max(r["hold_nm"][i] for r in rows) for i in (0, 1)],
        "holds_over_rated": [sum(r["hold_nm"][i] > RATED_NM for r in rows) for i in (0, 1)],
        "most_peak_nm": [max(r["peak_nm"][i] for r in rows) for i in (0, 1)],
        "most_speed_rad_s": max(r["peak_speed_rad_s"] for r in rows), "servo_fastest_rad_s": round(FASTEST_RAD_S, 2),
        "most_accel_rad_s2": max(r["peak_accel_rad_s2"] for r in rows), "accel_150_rad_s2": ACCEL_150_RAD_S2,
    }
    print(json.dumps(summary, indent=1), flush=True)
    for r in rows:
        if r["aim_contact"] or r["frames_colliding"] or r["hold_nm"][0] > RATED_NM:
            print(json.dumps({k: r[k] for k in ("name", "counts", "off_deg", "aim_contact", "frames_colliding",
                                                 "first_colliding", "hold_nm", "hold_joint", "still_clear_mm")}), flush=True)
    json.dump({"summary": summary, "looks": rows}, open(out, "w"), indent=1)
