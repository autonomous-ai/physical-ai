"""Feed the three fixed positions from the public group wave to the local counter."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess

import cv2 as cv
import numpy as np

from controls import model


def read(movie, models, gains=(1.,)):
    if sha256(movie.read_bytes()).hexdigest() != "4be68b156d3281f5c4c2a777c75060479635eb75486b704f183a70c5db08972e":
        raise ValueError("expected HandWaveExample.webm")
    detector = cv.FaceDetectorYN.create(
        model(models / "face_detection_yunet_2023mar.onnx",
              "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"),
        "", (1920, 1080), 0.6)
    recogniser = cv.FaceRecognizerSF.create(
        model(models / "face_recognition_sface_2021dec.onnx",
              "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79"), "")
    cap = cv.VideoCapture(str(movie))
    assert cap.get(cv.CAP_PROP_FPS) == 30
    # Each 5-second section uses its own source frames, even when the same
    # position is played twice. Require the three separate boxes in every look.
    wanted = {int(step * 30 / 4) + side: side for side in range(2) for step in range(20)}
    assert len(wanted) == 40
    samples = {g: [[], []] for g in gains}
    for i in range(max(wanted) + 1):
        if not cap.grab():
            raise ValueError("short movie")
        if i not in wanted:
            continue
        ok, frame = cap.retrieve()
        assert ok and frame.shape[:2] == (1080, 1920)
        _, faces = detector.detect(frame)
        if faces is None or len(faces) != 3:
            raise ValueError(f"expected three positions in frame {i}")
        faces = sorted(faces, key=lambda f: f[0])
        if any(a[0] + a[2] >= b[0] for a, b in zip(faces, faces[1:])):
            raise ValueError("overlapping faces")
        crops = [recogniser.alignCrop(frame, face) for face in faces]
        for gain, sections in samples.items():
            row = []
            for crop in crops:
                vector = recogniser.feature(cv.convertScaleAbs(crop, alpha=gain)).flatten()
                row.append((vector / np.linalg.norm(vector)).tolist())
            sections[wanted[i]].append(row)
    cap.release()
    return samples


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("movie", type=Path)
    parser.add_argument("models", type=Path)
    parser.add_argument("--stay", action="store_true",
                        help="keep the replacement in view with at most one reading of the first sitter")
    args = parser.parse_args()
    cv.setNumThreads(2)
    subprocess.run(["cargo", "run", "--quiet", "--offline", "--", "--stay" if args.stay else "--pairs"],
                   input=json.dumps(read(args.movie, args.models)[1.]), text=True, check=True)
