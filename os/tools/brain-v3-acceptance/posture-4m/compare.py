"""Check CI results from downloaded plays-N folders. Write the per-report and per-play CSVs."""

import csv
import json
import math
import runpy
import sys
from pathlib import Path
from statistics import median

reader = runpy.run_path(str(Path(__file__).resolve().parents[1] / "measure-posture.py"))
measure, records, values = (reader[key] for key in ("measure", "records", "values"))


def read(folder):
    case, original, ci_errors = measure(folder, respect_publication=False)
    with (folder / "posture.csv").open() as f:
        assert list(csv.DictReader(f)) == [
            {k: str(v) for k, v in r.items()} for r in original
        ]
    assert ("CASE ok " in (folder / "check.log").read_text()) == (not ci_errors)
    _, rows, errors = measure(folder)
    assert [r["pose_seq"] for r in original] == [r["pose_seq"] for r in rows]
    topics = records(folder / "rec.jsonl")
    limits = topics["body/limits"]
    assert len({json.dumps(l["joints"], sort_keys=True) for h, l, r in limits}) == 1
    frame = {j["name"]: j for j in limits[0][1]["joints"]}
    joints = topics["body/joint_states"]
    poses = topics["body/posture"]
    kind = case["kind"]
    asked = case["ask_us"]

    # Estimate when the next consumer could see each sample. CLOCK_MONOTONIC
    # for posture, body uptime plus the publishers' relative epoch for the joints.
    def epoch(trace):
        return median(h["at_unix_ms"] * 1000 - h["at_us"] for h, p, r in trace)

    shift = epoch(joints) - epoch(poses)
    obs = [(h["at_us"] + shift, h["seq"], *values(p, frame)) for h, p, r in joints]

    def last(at):
        return next(q for q in reversed(obs) if q[0] <= at)

    reports = {h["seq"]: (h, p) for h, p, r in poses}
    joint_states = {h["seq"]: p for h, p, r in joints}
    wall = {h["seq"]: h["at_unix_ms"] for h, p, r in joints}
    for row, ci in zip(rows, original):
        pose_wall = reports[row["pose_seq"]][0]["at_unix_ms"]
        row.update(
            pose_unix_ms=pose_wall,
            joint_unix_ms=wall[row["joint_seq"]],
            ci_joint_seq=ci["joint_seq"],
            ci_joint_unix_ms=wall[ci["joint_seq"]],
            ci_matched=ci["matched"],
        )
        assert row["joint_unix_ms"] <= pose_wall
        if ci["joint_seq"] != row["joint_seq"]:
            assert row["ci_joint_unix_ms"] > pose_wall
        reading = joint_states[row["joint_seq"]]
        targets = dict(reading, position=reading["commanded"])
        target_yaw, target_pitch, target_share = values(targets, frame)
        row["target_yaw"] = round(math.degrees(target_yaw), 4)
        row["target_pitch"] = round(math.degrees(target_pitch), 4)
        row["target_share"] = target_share
        h, p = reports[row["pose_seq"]]
        row["publish_delay_ms"] = round((h["at_us"] - p["at_us"]) / 1000, 3)
    at_rest = None
    if kind == "push":
        at_rest = next(
            (row for row in rows if row["time_s"] > 2.6 and not row["moving"]), None
        )
        # Observe the hand placement after the simulator has released the base.
        moment = asked + 3_500_000
    else:
        what = ("move." if kind == "aside" else "act.") + case["move"]

        def mark(status):
            return next(
                r
                for h, p, r in topics["act/progress"]
                if p["what"] == what and p["status"] == status
            )

        moment = (
            mark("done") + 500000
            if kind == "aside"
            else (mark("started") + mark("done")) / 2
        )
    _t, seq, yaw, pitch, share = last(moment)
    h, p = next((h, p) for h, p, r in reversed(poses) if h["at_us"] <= moment)
    # A separate snapshot checks what the cached report says between updates.
    # It is not used to match individual observations.
    captured = {r["pose_seq"] for r in rows}
    assert h["seq"] in captured
    return rows, {
        "seed": case["seed"],
        "kind": kind,
        "move": case.get("move", "push"),
        "ci_result": ", ".join(ci_errors) or "pass",
        "result": ", ".join(errors) or "pass",
        "reports": len(rows),
        "matched": sum(r["matched"] for r in rows),
        "yaw_min": min(r["yaw"] for r in rows),
        "yaw_max": max(r["yaw"] for r in rows),
        "pitch_min": min(r["pitch"] for r in rows),
        "pitch_max": max(r["pitch"] for r in rows),
        "share_min": min(r["share"] for r in rows),
        "share_max": max(r["share"] for r in rows),
        "sample_s": round((moment - asked) / 1e6, 4),
        "joint_seq": seq,
        "pose_seq": h["seq"],
        "cached_age_ms": round((moment - p["at_us"]) / 1000, 1),
        "yaw": round(math.degrees(yaw), 4),
        "cached_yaw": round(math.degrees(p["aim"]["yaw_rad"]), 4),
        "pitch": round(math.degrees(pitch), 4),
        "cached_pitch": round(math.degrees(p["aim"]["pitch_rad"]), 4),
        "share": share,
        "cached_share": p["share"],
        "moving": p["moving"],
        "by_hand": p["by_hand"],
        "stand": p["stand"],
        "first_rest_s": at_rest and at_rest["time_s"],
        "first_rest_by_hand": at_rest and at_rest["by_hand"],
        "folder": folder.parent.name + "/" + folder.name,
    }


def write(path, rows):
    with path.open("w") as f:
        out = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        out.writeheader()
        out.writerows(rows)


def main(root, output):
    rows = []
    plays = []
    for case in sorted(
        root.rglob("cases.json"), key=lambda f: json.loads(f.read_text())["seed"]
    ):
        samples, summary = read(case.parent)
        rows.extend(samples)
        plays.append(summary)
    assert [p["seed"] for p in plays] == list(range(1, 31))
    write(output / "reports.csv", rows)
    write(output / "plays.csv", plays)
    for kind in ("aside", "dance", "push"):
        trials = [p for p in plays if p["kind"] == kind]
        print(
            kind,
            sum(p["result"] == "pass" for p in trials),
            "of",
            len(trials),
            sum(p["matched"] for p in trials),
            "of",
            sum(p["reports"] for p in trials),
            "reports",
        )
        print(
            "largest gap between cached and current pose at checkpoint",
            [
                round(max(abs(p["cached_" + k] - p[k]) for p in trials), 3)
                for k in ("yaw", "pitch", "share")
            ],
        )


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
