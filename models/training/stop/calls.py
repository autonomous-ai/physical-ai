"""How often stop.onnx takes "Hey Lamp" for a stop, and how often it hears "Hey Lamp, stop".

    python calls.py NAME=MODEL.onnx ... [--bars 0.7,0.8,0.9]

Generated voices never trained on (speak.py calling, calling-to-stop --split
test), each alone and plainly under another held-out generated voice 0 and
10 dB louder, in a room. A clip counts once, at its highest score from its
start to 0.7 s after its end. The same mixes are given to every model.
"""

from __future__ import annotations

import argparse

import numpy as np
import onnxruntime
import soundfile as sf
import json

from features import FrontEnd, stacks
from make_data import RATE, Voices, scaled
from mix import active_level, mixture, place, room
from store import CACHE, Store

LEAD = 2 * RATE


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("models", nargs="+")
    p.add_argument("--bars", default="0.7,0.8,0.9")
    args = p.parse_args()
    bars = [float(x) for x in args.bars.split(",")]
    options = onnxruntime.SessionOptions()
    options.intra_op_num_threads = 1
    models = {}
    for given in args.models:
        name, path = given.split("=", 1)
        models[name] = onnxruntime.InferenceSession(path, options, providers=["CPUExecutionProvider"])
    front = FrontEnd(CACHE / "oww", threads=4)
    voices = Voices(Store("piper-talk-test"), lambda m: True)
    for kind in ["calling", "calling-to-stop"]:
        folder = CACHE / "made" / "piper" / f"{kind}-test"
        rows = [json.loads(x) for f in sorted(folder.glob("index-*.jsonl")) for x in f.read_text().splitlines()]
        rows.sort(key=lambda r: r["path"])
        for under in [None, 0, 10]:
            best = {name: [] for name in models}
            for n, row in enumerate(rows):
                rng = np.random.default_rng([n, 0 if under is None else 1 + under])
                clip, _ = sf.read(folder / row["path"], dtype="int16")
                clip = clip.astype(np.float32)
                length = LEAD + len(clip) + int(0.7 * RATE)
                person = room(scaled(place(clip, LEAD, length), active_level(clip), -24.0), rng)
                other = None
                if under is not None:
                    other = voices.stretch(rng, length)
                    other = scaled(other, active_level(other), -24.0 + under)
                x = stacks(front.of(mixture(person, other))).astype(np.float32)
                for name, model in models.items():
                    best[name].append(max(float(model.run(None, {"input": one[None]})[0][0, 0]) for one in x))
            what = "alone" if under is None else f"under a voice {under} dB louder"
            for name, scores in best.items():
                counts = "  ".join(f"{b}: {sum(s >= b for s in scores)}" for b in bars)
                print(f"{kind:16} {what:28} {name:10} of {len(scores)}  {counts}", flush=True)


if __name__ == "__main__":
    main()
