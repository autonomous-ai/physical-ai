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
    for frame_index, path in enumerate(sorted(folder.glob("*.png"))):
        frame = cv.imread(str(path))
        height, width = frame.shape[:2]
        detector.setInputSize((width, height))
        _, faces = detector.detect(frame)
        if faces is None:
            continue
        near = [f for f in faces if f[3] / height >= 0.10]
        if len(near) != 1:
            continue
        digest = sha256(frame.tobytes()).digest()
        v = recogniser.feature(recogniser.alignCrop(frame, near[0])).flatten()
        x, y, w, h = near[0][:4]
        edges = np.clip([x / width, y / height, (x + w) / width, (y + h) / height], 0, 1)
        yield digest not in seen, (frame_index, edges.tolist(), (v / np.linalg.norm(v)).tolist())
        seen.add(digest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("val", type=Path)
    parser.add_argument("models", type=Path)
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
    with subprocess.Popen(["cargo", "run", "--quiet", "--offline", "--bin", "box-proof"],
                          stdin=subprocess.PIPE, text=True) as counter:
        for folder in folders:
            values = list(pictures(folder, detector, recogniser))
            for group in (0, 1):
                series = [v for fresh, v in values if fresh or not group]
                print(json.dumps([group, series]), file=counter.stdin)
    if counter.returncode:
        raise SystemExit(counter.returncode)


if __name__ == "__main__":
    main()
