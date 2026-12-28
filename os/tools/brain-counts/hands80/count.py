"""Replay Hands on 80 distinct clips or photo series. See README.md."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import struct
import subprocess

import cv2 as cv
import numpy as np
import onnxruntime as ort

from report import GOALS

PINS = {
    "face_detection_yunet_2023mar": "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
    "palm_detection_mediapipe_2023feb": "78ff51c38496b7fc8b8ebdb6cc8c1abb02fa6c38427c6848254cdaba57fcce7c",
    "handpose_estimation_mediapipe_2023feb": "db0898ae717b76b075d9bf563af315b29562e11f8df5027a1ef07b02bef6d81c",
}
TV = "0ab9ba7f24ffbfd250e6df7f53a13a0ebc26aaac"
WAVES = {
    "real.webm": "4be68b156d3281f5c4c2a777c75060479635eb75486b704f183a70c5db08972e",
    "0.mp4": "1b22164ac57cc649596c481a70615908c1b0d2c8d3c8f2d68e62d58e7b4a4697",
    "1.mp4": "a0adf3da77c30242fba735cb114001198883ef6d7e01ab75ebea949b9e870a60",
    "2.mp4": "f0ce67d5676e1ad4bbb89c173905990c8af101cf45a2b9e993aa1282df89623b",
    "3.mp4": "4d2be607dabd3877711a83a9ecc9a231f42a6a24ab6f5281b49b1e26b5ef32b1",
    "4.mp4": "9585d5f184ac17f90990870826b75173aefd91fba1ea88f13266a0867be8890e",
    "5.mp4": "9a3d0b02153e454d3c55b41ae4b8de302c03e20714d07b275a420721a051ff39",
    "6.mp4": "1aa2f49b88eaf9322da190060d90f86459660fff1e320e7699ad88cb20097b57",
    "8.mp4": "6fdb7e0949d6ee474c6055d18bde65e19f2c3afc754a09c6be30eb4aa4b9ba3b",
    "9.mp4": "ad5e10cbcb787e2abacf8f7450d2e5d747c20527dc9ad9f981d5b0a60d98a289",
}


def sources(root):
    manifest = root / "tv/val.csv"
    expected = "3f045665ffa72d90f2efdb4ab9a5c697a8e773aacaaa304d2c2b56300062076a"
    if hashlib.sha256(manifest.read_bytes()).hexdigest() != expected:
        raise ValueError(f"need validation list at {TV}")
    seen = Counter()
    for folder, _, number in csv.reader(manifest.read_text().splitlines(), delimiter=";"):
        label = {"0": "swipe", "1": "swipe", "2": "stop", "4": "thumb"}.get(number)
        if label and seen[label] < GOALS[label]:
            seen[label] += 1
            yield label, root / "tv/val" / folder
    for name, sha in WAVES.items():
        path = root / "wan" / name
        if hashlib.sha256(path.read_bytes()).hexdigest() != sha:
            raise ValueError(f"unexpected video {name}")
        yield ("wave" if name == "real.webm" else "wave-synthetic"), path


def sample_indices(hz, size):
    if hz < 8:
        raise ValueError("need at least eight distinct frame positions per second")
    return [round(t * hz / 8) for t in range(1 + int(8 * (size - 1) / hz))]


def sequence(path, photo_hz):
    """Choose distinct frame indices. The 4 Hz series is every second sample."""
    if path.is_dir():
        files = sorted(f for f in path.iterdir() if f.suffix.lower() in (".jpg", ".jpeg", ".png"))
        if len(files) != 30:
            raise ValueError(f"expected 30 photos, found {len(files)}")
        for i in sample_indices(photo_hz, len(files)):
            frame = cv.imread(str(files[i]))
            if frame is None:
                raise ValueError(f"unreadable {files[i]}")
            yield frame
    else:
        cap = cv.VideoCapture(str(path))
        fps = cap.get(cv.CAP_PROP_FPS)
        if not cap.isOpened() or not np.isfinite(fps) or fps < 8:
            cap.release()
            raise ValueError("video cannot supply eight distinct frames per second")
        tick = index = 0
        try:
            while cap.grab():
                if index == round(tick * fps / 8):
                    ok, frame = cap.retrieve()
                    if not ok:
                        raise ValueError("unreadable frame")
                    yield frame
                    tick += 1
                index += 1
        finally:
            cap.release()


def models(root):
    options = ort.SessionOptions()
    options.intra_op_num_threads = options.inter_op_num_threads = 1
    paths = []
    for name, sha in PINS.items():
        path = root / "models" / (name + ".onnx")
        if hashlib.sha256(path.read_bytes()).hexdigest() != sha:
            raise ValueError(f"unexpected {name} weights")
        paths.append(str(path))
    detector = cv.FaceDetectorYN.create(paths[0], "", (320, 240), 0.6, 0.3, 50)
    nets = {code: ort.InferenceSession(path, options, providers=["CPUExecutionProvider"])
            for code, path in zip((b"P", b"H"), paths[1:])}
    return detector, nets


def ask(proc, nets, frame, face, tick, mode):
    h, w = frame.shape[:2]
    proc.stdin.write(struct.pack("<c7f", mode, w, h, *face, tick))
    proc.stdin.write(frame.tobytes())
    while True:
        proc.stdin.flush()
        code = proc.stdout.read(1)
        if code == b"R":
            info = proc.stdout.readline().decode().split()
            return int(info[0]), int(info[1]), int(info[2]), int(info[3]), [s.split(":") for s in info[4:]]
        if code not in nets:
            raise RuntimeError("unexpected output from runner")
        side = 192 if code == b"P" else 224
        rgb = np.frombuffer(proc.stdout.read(side * side * 3), np.uint8).reshape(1, side, side, 3)
        a, b, *_ = nets[code].run(None, {"input_1": rgb.astype(np.float32) / 255})
        proc.stdin.write(a.astype("<f4").tobytes())
        proc.stdin.write(b.astype("<f4").tobytes())


def frame_info(img, detector):
    h, w = img.shape[:2]
    detector.setInputSize((w, h))
    _, faces = detector.detect(img)
    face = (0.,) * 4 if faces is None else max(faces, key=lambda f: f[3])[:4]
    near = face[3] >= 0.1 * h
    if not near:
        face = (0.,) * 4
    rgb = cv.cvtColor(img, cv.COLOR_BGR2RGB)
    return rgb, face, near


def measure(frames, detector, nets, proc, *, crops=True):
    rows = []
    for tick, img in enumerate(frames):
        rgb, face, near = frame_info(img, detector)
        palms, four, eight, shifted, marks = ask(proc, nets, rgb, face, tick, b"B")
        row = dict(near=bool(near), palm=bool(palms), hand=bool(marks), four=four, eight=eight, shifted=shifted,
                   size=max((float(a[2]) for a in marks), default=None),
                   raised=any(a[1] == "1" for a in marks), thumb=any(a[0] == "ThumbsUp" for a in marks),
                   open=any(a[0] == "OpenPalm" for a in marks))
        if crops and tick % 2 == 0:
            # Diagnostics only. No face required for the whole image or the four tiles.
            row["whole"] = bool(ask(proc, nets, rgb, face, tick, b"W")[4])
            row["closer"] = any(ask(proc, nets, rgb, face, tick, mode)[4]
                                for mode in (b"0", b"1", b"2", b"3"))
        rows.append(row)
    if not rows:
        raise ValueError("empty sequence")
    return rows


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("--photo-hz", type=int, default=10)
    args = p.parse_args()
    if args.photo_hz < 8:
        p.error("need at least eight distinct frames per second")
    cv.setNumThreads(1)
    detector, nets = models(args.root)
    clips = list(sources(args.root))
    if Counter(label for label, _ in clips) != GOALS or len(set(path for _, path in clips)) != 80:
        p.error("need 80 distinct sources in the fixed split")
    with subprocess.Popen([str(args.root.resolve() / "runner")], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        for label, path in clips:
            frames = measure(sequence(path, args.photo_hz), detector, nets, proc)
            print(json.dumps(dict(label=label, frames=frames)), flush=True)
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("runner failed")


if __name__ == "__main__":
    main()
