"""Offline comparison only. One top class per pre-segmented series."""
import argparse
from collections import Counter
import hashlib
import importlib.util
from pathlib import Path

import cv2 as cv
import numpy as np
import torch

from count import GOALS, sequence, sources

CODE = "c0ddbc356368e69b8048653fddbf86a9f393f58905d5e1b3013db963506f7e35"
WEIGHTS = "da56d12597699a34c51834d059669679049cd9d530876279259a1eed8bb34688"
# Official demo class order. Shaking Hand is a proxy, not a greeting label.
TARGET = {"stop": 14, "thumb": 20, "wave": 9, "wave-synthetic": 9}
BUFFERS = [(3, 56), (4, 28), (4, 28)] + [(8, 14)] * 3 + [(12, 14)] * 2 + [(20, 7)] * 2


def load(root):
    code, weights = root / "mobilenet_v2_tsm.py", root / "tsm.pth"
    for path, digest in [(code, CODE), (weights, WEIGHTS)]:
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected {path.name}")
    spec = importlib.util.spec_from_file_location("tsm", code)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    model = module.MobileNetV2(n_class=27)
    model.load_state_dict(torch.load(weights, weights_only=True, map_location="cpu"))
    return model.eval()


def prepare(frame):
    h, w = frame.shape[:2]
    scale = 256 / min(h, w)
    image = cv.resize(frame, (round(w * scale), round(h * scale)))
    y, x = [(s - 224) // 2 for s in image.shape[:2]]
    rgb = cv.cvtColor(image[y:y + 224, x:x + 224], cv.COLOR_BGR2RGB)
    norm = (rgb.astype(np.float32) / 255 - [.485, .456, .406]) / [.229, .224, .225]
    return torch.from_numpy(norm.astype(np.float32)).permute(2, 0, 1)[None].contiguous()


def predict(model, frames):
    state = [torch.zeros(1, n, s, s) for n, s in BUFFERS]
    scores = []
    for frame in frames:
        logits, *state = model(frame, *state)
        scores.append(logits)
    return int(torch.stack(scores).mean(0).argmax())


@torch.no_grad()
def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    args = p.parse_args()
    cv.setNumThreads(1)
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    model = load(args.root)
    clips = list(sources(args.root))
    if Counter(label for label, _ in clips) != GOALS:
        p.error("incomplete split")
    results = {hz: {k: Counter() for k in GOALS} for hz in (4, 8)}
    for label, path in clips:
        frames = [prepare(f) for f in sequence(path, 10)]
        for hz, counts in results.items():
            counts[label][predict(model, frames[::8 // hz])] += 1
    for hz, counts in results.items():
        print(hz, "Hz")
        for name, hits in counts.items():
            print(name, dict(hits))
        correct = sum(counts[k][v] for k, v in TARGET.items())
        false = sum(counts["swipe"][v] for v in set(TARGET.values()))
        print(f"correct {correct}/40, false {false}/40")


if __name__ == "__main__":
    main()
