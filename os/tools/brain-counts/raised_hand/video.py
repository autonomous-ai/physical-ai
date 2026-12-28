"""Replay #11607's saved hand features. See README.md for the bars and inputs."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
from statistics import median

# Use the offline judge and finger geometry shipped in lampos-rows-11607.
# They live on PYTHONPATH only for the replay.
import lamp_rules as judge
import numpy as np
import rules

BASE = (4, 6)
FASTER = (8, 6)
EQUAL_TIME = (8, 11)  # 10 gaps at 8 Hz = 5 gaps at 4 Hz
EXPECTED = {"Jester test": (25, 150), "Jester dev": (7, 40), "hi/bye": (54, 95)}
STAGES = ("no face", "no hand", "outside crop", "no open palm", "out of position",
          "hold incomplete", "said")


def segments(path):
    """Same adjacent-label merge as #11607 hibye_signs.segments, before choosing open."""
    by_clip = defaultdict(list)
    with path.open() as lines:
        for line in lines:
            _, label, clip, a, b, _ = line.split("\t")
            by_clip[clip].append((label, float(a), float(b)))
    for clip, intervals in by_clip.items():
        merged = []
        for label, a, b in sorted(intervals, key=lambda r: r[1]):
            if merged and merged[-1][0] == label and a - merged[-1][2] <= 0.05:
                merged[-1] = (label, merged[-1][1], b)
            else:
                merged.append((label, a, b))
        yield clip, [(a - 1.0, b + 1.5) for label, a, b in merged if label == "open"]


def prepare(frame, width, height):
    """Same inputs as raised_score.hands_of. Keep the furthest stage independently of the hold."""
    face = frame.get("face")
    if face is None or frame.get("hands") is None:
        return None, [], int(face is not None), None
    aspect = width / height
    side = face[2] * width * 5.5
    if side >= 0.9 * max(width, height):
        side = max(width, height)
    hands, sizes, stage = [], [], 1
    for raw in frame["hands"]:
        x, y = raw["c"]
        palm = raw["palm"]
        if palm <= 0:
            continue
        lm = np.asarray(raw["lm"])[:, :2] * [width, height]
        opened = rules.hand_gesture(lm) == "open_palm"
        hands.append(dict(x=x, y=y, palm=palm, pose="open_palm" if opened else None))
        stage = max(stage, 2)
        if not judge.reaches(face, x, y, aspect):
            continue
        sizes.append(192 * palm * width / side)
        stage = max(stage, 3)
        if opened:
            dx, _ = judge.from_face(face, x, y, aspect)
            raised = y < judge.neck(face) and abs(dx) >= judge.RAISED_BESIDE
            stage = max(stage, 5 if raised else 4)
    return face, hands, stage, max(sizes, default=None)


def samples(times, hz):
    """Nearest frame as in #11607. Reusing a frame could manufacture a hold."""
    i, t = 0, times[0]
    if any(b <= a for a, b in zip(times, times[1:])):
        raise ValueError("frame times must increase")
    last = -1
    while t <= times[-1] + 1e-6:
        while i + 1 < len(times) and abs(times[i + 1] - t) <= abs(times[i] - t):
            i += 1
        if i == last:
            raise ValueError("not enough source frames for this rate")
        yield t, i
        last = i
        t += 1 / hz


# The first stage which never lasted six looks. A passing run only sets
# an upper bound because the hand can change between looks.
LIMITS = ("too few looks", "near face", "palm", "palm or landmarks (no palm rows)",
          "landmarks", "reach", "open palm", "position", "tracking, movement or rearming")


def limit(looks, hold):
    """Each look has a stage and the raw frame's optional palm detections."""
    if len(looks) < hold:
        return LIMITS[0]
    best = 0
    for start in range(len(looks) - hold + 1):
        run = looks[start:start + hold]
        stage = min(s for s, _ in run)
        if stage == 1:
            # A hand with landmarks proves a palm even if the detector
            # rows were omitted. None means unrecorded, [] means no palm.
            missing = [palms for s, palms in run if s == 1]
            if [] in missing:
                at = 2
            elif None in missing:
                at = 3
            else:
                at = 4
        else:
            at = 1 if stage == 0 else stage + 3
        best = max(best, at)
    return LIMITS[best]


def score(row, windows):
    width, height = row["w"], row["h"]
    frames = row["frames"]
    times = [f["t"] for f in frames]
    features = {}
    results = [dict() for _ in windows]
    for hz, hold in (BASE, FASTER, EQUAL_TIME):
        judge.RAISED_HOLD_LOOKS = hold
        judge.RAISED_STILL_PALMS = 0.25
        track = judge.Gestures()
        observations = []
        for t, i in samples(times, hz):
            if i not in features:
                features[i] = prepare(frames[i], width, height)
            face, hands, stage, size = features[i]
            said = track.look(int(t * 1e6), hands, face, width / height)
            hit = any(kind == "raised_hand" for kind, _, _ in said)
            observations.append((t, 6 if hit else stage, size, frames[i].get("palms")))
        for (a, b), result in zip(windows, results):
            here = [(s, p, palms) for t, s, p, palms in observations if a <= t <= b]
            if not here:
                raise ValueError("label has no frames in its scoring window")
            result[hz, hold] = max(s for s, _, _ in here)
            if (hz, hold) == BASE:
                if result[BASE] < 6:
                    result["limit"] = limit([(s, palms) for s, _, palms in here], hold)
                sizes = [p for _, p, _ in here if p is not None]
                result["size"] = median(sizes) if sizes else None
    return results


def report(name, rows):
    hits = sum(r[BASE] == 6 for r in rows)
    print(name, "4 Hz", hits, "/", len(rows))
    if (hits, len(rows)) != EXPECTED[name]:
        print("baseline mismatch, no verdict")
        return False
    misses = len(rows) - hits
    stages = Counter(r[BASE] for r in rows)
    for i, stage in enumerate(STAGES):
        print(" ", stage, stages[i])
    limits = Counter(r["limit"] for r in rows if r[BASE] < 6)
    print("  misses by first condition without a six-look run")
    for label in LIMITS:
        print("   ", label, limits[label])
    for setting in (FASTER, EQUAL_TIME):
        gains = sum(r[BASE] < 6 and r[setting] == 6 for r in rows)
        losses = sum(r[BASE] == 6 and r[setting] < 6 for r in rows)
        print("  8 Hz hold", setting[1], "gained", gains, "lost", losses, "net", gains - losses)
        if setting == EQUAL_TIME:
            print("  cadence bar", "met" if 2 * (gains - losses) > misses else "missed")
    for seen in (False, True):
        sizes = [r["size"] for r in rows if (r[BASE] == 6) == seen and r["size"] is not None]
        print("  detected palm pixels", "hits" if seen else "misses", "n", len(sizes),
              "median", round(median(sizes), 1) if sizes else "unknown")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="lamp-vision-evals folder")
    args = parser.parse_args()
    data = args.root / "data/gestures-wave-20261216"
    groups = defaultdict(list)
    with (data / "final-all/jester-features-all.jsonl").open() as lines:
        for line in lines:
            row = json.loads(line)
            if row["label"] == "Stop Sign" and row["frames"]:
                groups["Jester " + row["split"]] += score(row, [(-float("inf"), float("inf"))])
    intervals = dict(segments(args.root / "datasets/hibye/aligned.tsv"))
    with (data / "hibye/video-features-15fps.jsonl").open() as lines:
        for line in lines:
            row = json.loads(line)
            windows = intervals.get(row["id"])
            if windows:
                groups["hi/bye"] += score(row, windows)
    ok = [report(name, groups[name]) for name in EXPECTED]
    return 0 if all(ok) else 1


if __name__ == "__main__":
    raise SystemExit(main())
