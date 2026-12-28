"""Independent Columbia gaze frames for pai-eyes' gaze_replay example."""

import argparse
import json
import subprocess
from pathlib import Path
from statistics import median


def photos():
    # Pair each subject at a fixed pose. Both axes must be at the outer
    # targets for the offset to exceed the lamp's 16 degree boundary.
    for k in range(50):
        head = (-30, -15, 0, 15, 30)[k % 5]
        for v, h in ((0, 0), ((-10, 10)[k % 2], (-15, 15)[(k // 2) % 2])):
            yield f"{k + 1:04d}_2m_{head}P_{v}V_{h}H.jpg", h == 0, head


def prepare(source, recording):
    frames = recording / "frames"
    frames.mkdir(parents=True)
    with (recording / "looks.jsonl").open("w") as out:
        for i, (name, _, _) in enumerate(photos(), start=1):
            # Fit the entire picture below the decoder limit. No face selection.
            original = source / name[:4] / name
            if not original.exists():
                original = source / name
            subprocess.run(
                [
                    "ffmpeg",
                    "-nostdin",
                    "-v",
                    "error",
                    "-n",
                    "-i",
                    original,
                    "-vf",
                    "scale=1536:1024:flags=area",
                    "-q:v",
                    "2",
                    frames / name,
                ],
                check=True,
            )
            print(
                json.dumps({"frame": name, "at_us": i * 2000000, "at_unix_ms": i * 2000}), file=out
            )


def summarize(rows):
    labels = list(photos())
    if len(rows) != len(labels):
        raise ValueError("expected one result for each of the 100 frames")
    for i, row in enumerate(rows, start=1):
        if row["at_unix_ms"] != i * 2000:
            raise ValueError("missing or reordered result")
    for target in sorted({name.split("P_")[1] for name, _, _ in labels}):
        group = [
            r
            for r, (name, _, _) in zip(rows, labels)
            if name.endswith("P_" + target) and r["xgaze_deg"] is not None
        ]
        if group:
            print(
                target,
                "inside cone",
                sum(r["xgaze_deg"] <= 16 for r in group),
                "/",
                len(group),
                "median pitch",
                median(r["xgaze_pitch_deg"] for r in group),
                "median yaw",
                median(r["xgaze_yaw_deg"] for r in group),
            )
    for key in ("xgaze_deg", "head_iris_deg", "fused_deg", "blend_deg"):
        correct = [0, 0]
        missing = 0
        poses = {}
        for (_, target, pose), row in zip(labels, rows):
            angle = row[key]
            # Use the lamp's existing line. No votes across independent photos.
            right = angle is not None and (angle <= 16) == target
            missing += angle is None
            correct[int(target)] += right
            poses[pose] = poses.get(pose, 0) + right
        # A diagnostic upper bound only. No line is saved or applied.
        angles = [r[key] for r in rows]
        lines = [-1] + [a for a in angles if a is not None]
        ceiling = max(
            sum(a is not None and (a <= line) == label for a, (_, label, _) in zip(angles, labels))
            for line in lines
        )
        print(
            key,
            sum(correct),
            "/100, camera",
            correct[1],
            "/50, away",
            correct[0],
            "/50, missing",
            missing,
            "by head pose",
            poses,
            "any one line at best",
            ceiling,
        )


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("source", type=Path)
    ap.add_argument("recording", type=Path)
    ap.add_argument("models", type=Path)
    ap.add_argument("binary", type=Path)
    args = ap.parse_args()
    prepare(args.source, args.recording)
    results = args.recording / "readings.jsonl"
    subprocess.run(
        [
            args.binary,
            "--recording",
            args.recording,
            "--models",
            args.models,
            "--gaze-model",
            args.models / "eth.onnx",
            "--threads",
            "2",
            "--out",
            results,
        ],
        check=True,
    )
    summarize([json.loads(line) for line in results.read_text().splitlines()])
