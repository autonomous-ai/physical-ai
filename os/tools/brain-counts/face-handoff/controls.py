"""Run box-proof on the public validation series, in memory. Print counts only."""
from hashlib import sha256
from pathlib import Path
import argparse
import json
import subprocess

import cv2 as cv
import numpy as np


def model(path, digest):
    if sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError(f"unexpected model {path.name}")
    return str(path)


def pictures(folder, detector, recogniser):
    seen = set()
    for path in sorted(folder.glob("*.png")):
        frame = cv.imread(str(path))
        height, width = frame.shape[:2]
        luma = cv.mean(cv.cvtColor(frame, cv.COLOR_BGR2GRAY))[0]
        detector.setInputSize((width, height))
        _, faces = detector.detect(frame)
        boxes = []
        near = []
        for i, f in enumerate([] if faces is None else faces):
            x, y, w, h = f[:4]
            boxes.append(np.clip([x/width, y/height, (x+w)/width, (y+h)/height], 0, 1).tolist())
            if h/height >= 0.10:
                near.append(i)
        if len(near) != 1:
            yield boxes, None, luma
            continue
        digest = sha256(frame.tobytes()).digest()
        v = recogniser.feature(recogniser.alignCrop(frame, faces[near[0]])).flatten()
        yield boxes, (near[0], digest not in seen, (v / np.linalg.norm(v)).tolist()), luma
        seen.add(digest)


def read_counts(path):
    cases = {}
    for line in path.read_text().splitlines():
        ix, hidden, phase, split = map(int, line.split())
        key = ix, hidden, phase
        if key in cases or split not in (0, 1) or not 0 <= phase <= 8:
            raise ValueError("invalid dropout count")
        cases[key] = split
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("val", type=Path)
    parser.add_argument("models", type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--seats-from", type=Path, help="follow splits from a dropout count into Seen")
    group.add_argument("--recover-from", nargs=2, type=Path, metavar=("OLD", "NEW"),
                       help="test recovery for splits found only in the second count")
    group.add_argument("--dropout", action="store_true",
                        help="repeat each stable series with one extra missing look")
    parser.add_argument("--delay", type=int, default=0, choices=(0, 100, 130),
                        help="delay the two recovery readings by this many seconds")
    args = parser.parse_args()
    if args.delay and not args.recover_from:
        parser.error("--delay needs --recover-from")
    cv.setNumThreads(2)
    detector = cv.FaceDetectorYN.create(
        model(args.models / "face_detection_yunet_2023mar.onnx",
              "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"),
        "", (320, 320), 0.6)
    recogniser = cv.FaceRecognizerSF.create(
        model(args.models / "face_recognition_sface_2021dec.onnx",
              "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79"), "")
    folders = sorted(args.val.glob("*/"))
    if len(folders) != 100:
        parser.error("expected the 100 validation folders")
    binary = "dropout" if args.dropout else "box-proof"
    command = ["cargo", "run", "--quiet", "--offline"]
    splits = {}
    if args.seats_from or args.recover_from:
        old = {}
        if args.recover_from:
            base, source = args.recover_from
            old = read_counts(base)
        else:
            source = args.seats_from
        cases = read_counts(source)
        if args.recover_from and cases.keys() != old.keys():
            parser.error("use dropout counts on the same inputs")
        for (ix, hidden, phase), split in cases.items():
            if split and not old.get((ix, hidden, phase)):
                splits.setdefault(ix, []).append([hidden, phase])
        if not splits or not set(splits).issubset(range(len(folders))):
            parser.error("expected splits from dropout")
        command += ["--", "--recover" if args.recover_from else "--seats"]
        if args.delay:
            command.append(str(args.delay))
    else:
        command += ["--bin", binary]
    with subprocess.Popen(command,
                          stdin=subprocess.PIPE, text=True) as counter:
        for ix, folder in enumerate(folders):
            if splits and ix not in splits:
                continue
            values = list(pictures(folder, detector, recogniser))
            payload = [ix, splits[ix], values] if splits else values
            print(json.dumps(payload), file=counter.stdin)
    if counter.returncode:
        raise SystemExit(counter.returncode)


if __name__ == "__main__":
    main()
