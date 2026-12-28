"""Offline, segmented experiment. Learn from TV train only, with a proxy wave."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import subprocess

import cv2 as cv
import numpy as np

from count import GOALS, ask, frame_info, models, sequence, sources


def training(root):
    # Bound CPU cost here. No subject identifiers or validation selection.
    seen = Counter()
    kinds = ["swipe", "swipe", "stop", "down", "thumb"]
    for folder, _, n in csv.reader((root / "tv/train.csv").read_text().splitlines(), delimiter=";"):
        if seen[n] < 30:
            seen[n] += 1
            yield kinds[int(n)], root / "tv/train" / folder


def features(samples):
    """Motion in palm lengths and fractions of looks with a pose. No absolute locations."""
    data = np.asarray(samples, dtype=float)
    scale = np.median(data[:, 6])
    result = list(data[:, 7:].mean(axis=0))
    for series in (data[:, 0], data[:, 1], data[:, 2], data[:, 4], data[:, 2] - data[:, 4]):
        x = (series - series[0]) / scale
        steps = np.diff(x)
        distance = np.abs(steps).sum()
        result.extend([np.ptp(x), abs(x[-1]), distance, distance - abs(x[-1]),
                       abs(x[-1]) / distance if distance else 0])
    return result


def extract(root):
    cv.setNumThreads(1)
    detector, nets = models(root)
    train, test = list(training(root)), list(sources(root))
    if {p.name for _, p in train} & {p.name for _, p in test}:
        raise ValueError("shared series")
    with subprocess.Popen([str(root / "runner")], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        for split, items in [("train", train), ("test", test)]:
            for label, path in items:
                track = []
                for tick, frame in enumerate(sequence(path, 10)):
                    if tick % 2:
                        continue
                    rgb, face, _ = frame_info(frame, detector)
                    marks = ask(proc, nets, rgb, face, tick, b"T")[4]
                    if marks:
                        best = max(marks, key=lambda row: float(row[-1]))
                        track.append([*map(float, best[3:]), best[0] == "OpenPalm",
                                      best[0] == "ThumbsUp"])
                vector = features(track) if track else None
                proxy = None
                if split == "train" and label == "swipe" and len(track) > 1:
                    # Forward and back. No target clip supplies training examples.
                    proxy = features(track + track[-2::-1])
                print(json.dumps([split, label, vector, proxy], allow_nan=False), flush=True)
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("runner failed")


def fit(path):
    from sklearn.ensemble import RandomForestClassifier

    rows = [json.loads(line) for line in path.read_text().splitlines()]
    train = [(label, x) for split, label, x, _ in rows if split == "train"]
    test = [(label, x) for split, label, x, _ in rows if split == "test"]
    if len(train) != 150 or Counter(k for k, _ in test) != GOALS:
        raise ValueError("incomplete run")
    examples = [(k, x) for k, x in train if x]
    examples.extend(("wave", x) for split, _, _, x in rows if split == "train" and x)
    print("training", Counter(k for k, _ in examples))
    model = RandomForestClassifier(random_state=0, class_weight="balanced")
    model.fit([x for _, x in examples], [k for k, _ in examples])
    hits = {k: Counter() for k in GOALS}
    for k, x in test:
        hits[k][model.predict([x])[0] if x else "absent"] += 1
    for k, values in hits.items():
        print(k, dict(values))
    print("correct", sum(v[k.split("-")[0]] for k, v in hits.items() if k != "swipe"),
          "false", sum(hits["swipe"][k] for k in ("wave", "thumb", "stop")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["extract", "fit"])
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    (extract if args.action == "extract" else fit)(args.path)
