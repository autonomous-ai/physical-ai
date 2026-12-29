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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("val", type=Path)
    parser.add_argument("models", type=Path)
    parser.add_argument("--dropout", action="store_true",
                        help="repeat each stable series with one extra missing look")
    args = parser.parse_args()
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
    with subprocess.Popen(["cargo", "run", "--quiet", "--offline", "--bin", binary],
                          stdin=subprocess.PIPE, text=True) as counter:
        for folder in folders:
            values = list(pictures(folder, detector, recogniser))
            print(json.dumps(values), file=counter.stdin)
    if counter.returncode:
        raise SystemExit(counter.returncode)


if __name__ == "__main__":
    main()
