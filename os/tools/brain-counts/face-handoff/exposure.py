"""Stress the print comparison under a gain change. No cropped pictures saved."""
import argparse
import csv
import io
import json
from pathlib import Path
import subprocess

import cv2 as cv

from pairs import read


def test(before, after):
    result = subprocess.run(["cargo", "run", "--offline", "--quiet", "--", "--pairs"],
                            input=json.dumps([before, after]), text=True, capture_output=True,
                            check=True)
    cases = {}
    for row in csv.DictReader(io.StringIO(result.stdout)):
        if row["from"] == row["to"] and row["dx"] == "0" and row["gap"] in {"1", "3", "5"}:
            key = (row["from"], row["gap"])
            cases.setdefault(key, []).append(int(row["new_id"]))
    assert len(cases) == 9 and all(len(v) == 32 for v in cases.values())
    return sum(map(any, cases.values())), sum(map(sum, cases.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("movie", type=Path)
    parser.add_argument("models", type=Path)
    args = parser.parse_args()
    cv.setNumThreads(2)
    inputs = read(args.movie, args.models, (1., .5, .25, 1.5, 2.))
    print("gain before, gain after, cases split /9, phase runs split /288")
    for gain in inputs:
        for a, b in ([(1., gain), (gain, 1.)] if gain != 1. else [(1., 1.)]):
            print(a, b, *test(inputs[a][0], inputs[b][1]))
