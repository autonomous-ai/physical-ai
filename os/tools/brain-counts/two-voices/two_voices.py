#!/usr/bin/env python3
"""Can one piece of sound tell that two voices are in it? On pieces from a lamp's own microphone, with the lamp's own model (CAM++).

    two_voices.py PIECES.npz MODEL.onnx        # needs numpy and onnxruntime; sends nothing, writes nothing, prints numbers only

PIECES.npz is what hear-m2's `voices/another.py cut` writes: `v`, whose voice each piece is, and `x`, its 1.8 s at 16 kHz.

Two facts of a piece, both there today and thrown away or never asked for:
- `long`    how long the model's print is before `pai-same-voice` makes it 1. Costs nothing.
- `halves`  how alike the prints of its two halves are. Costs one more print's time.

Cases: a piece as it is; with another person's under it, as loud and 6 dB softer; and one person's first half with another's second half.
Each fact is held against the pieces with one voice: where 2 in 100 of those would be called two, how many of the others are found. And for the
pieces that matter, the muddled ones that are less like their own person than 95 in 100 clean ones, the same again.

Bars, fixed before any run on a lamp's sound: either fact is worth building on if it finds 30 in 100 of the muddled pieces that matter, as loud,
and `halves` 40 in 100 of the ones where somebody else goes on. Below that it isn't, and this is to be said."""
import collections
import os
import random
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np

FRAME, SHIFT, EACH = 400, 160, 600


def bank():
    """Kaldi's 80 mel bands, as `pai-same-voice` makes them."""
    mel = lambda hz: 1127 * np.log(1 + hz / 700)
    low, step = mel(20), (mel(8000) - mel(20)) / 81
    at, bands = mel(np.arange(256) * 16000 / 512), np.zeros((80, 257))
    for band in range(80):
        left = low + band * step
        bands[band, :256] = np.clip(np.minimum((at - left) / step, (left + 2 * step - at) / step), 0, None)
    return bands


BANK, WINDOW = bank(), (0.5 - 0.5 * np.cos(2 * np.pi * np.arange(FRAME) / (FRAME - 1))) ** 0.85
MODEL = None


def printed(sound):
    global MODEL
    if MODEL is None:
        import onnxruntime
        options = onnxruntime.SessionOptions()
        options.intra_op_num_threads = 1
        MODEL = onnxruntime.InferenceSession(sys.argv[2], options)
    frames = np.stack([sound[at:at + FRAME] for at in range(0, len(sound) - FRAME + 1, SHIFT)]).astype(np.float64)
    frames -= frames.mean(1, keepdims=True)
    louder = frames.copy()
    louder[:, 1:] -= 0.97 * frames[:, :-1]
    louder[:, 0] -= 0.97 * frames[:, 0]
    power = np.abs(np.fft.rfft(louder * WINDOW, 512)) ** 2 @ BANK.T
    banks = np.log(np.maximum(power, 1.1920929e-07))
    return MODEL.run(None, {MODEL.get_inputs()[0].name: (banks - banks.mean(0)).astype(np.float32)[None]})[0][0]


def alike(one, other):
    return float(one @ other / np.linalg.norm(one) / np.linalg.norm(other))


def facts(job):
    """Of each case its `long`, its `halves`, and how like its own person's other piece it is."""
    own, same, other = (sound / np.sqrt((sound ** 2).mean()) * 0.05 for sound in job)
    half, known = len(own) // 2, printed(same)
    cases = {"one voice": own, "two, as loud": own + other, "two, 6 dB softer": own + other * 0.501,
             "somebody else goes on": np.concatenate([own[:half], other[half:]])}
    told = {}
    for name, sound in cases.items():
        whole = printed(sound)
        told[name] = np.linalg.norm(whole), alike(printed(sound[:half]), printed(sound[half:])), alike(whole, known)
    return told


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    pieces = np.load(sys.argv[1])
    whose, sounds, chance = pieces["v"], pieces["x"].astype(np.float32), random.Random(28)
    of = collections.defaultdict(list)
    for at, voice in enumerate(whose):
        if voice != "-":
            of[str(voice)].append(at)
    voices = sorted(voice for voice in of if len(of[voice]) > 1)
    jobs = []
    for _ in range(EACH):
        own, other = chance.sample(voices, 2)
        jobs.append(tuple(sounds[at] for at in (*chance.sample(of[own], 2), chance.choice(of[other]))))
    with ProcessPoolExecutor(min(5, os.cpu_count() or 1)) as pool:
        rows = list(pool.map(facts, jobs, chunksize=10))
    told = {name: np.array([row[name] for row in rows]) for name in rows[0]}
    clean = told["one voice"]
    print(f"{len(voices)} voices, {len(sounds)} pieces, {EACH} a case")
    unlike = np.quantile(clean[:, 2], 0.05)
    for at, fact in enumerate(("long", "halves")):
        least = np.quantile(clean[:, at], 0.02)
        print(f"\n{fact}: found, where 2 in 100 pieces with one voice are called two")
        for name, rows_of in told.items():
            found, matters = rows_of[:, at] < least, rows_of[:, 2] < unlike
            part = f"{found[matters].mean():4.0%} of the {matters.sum()} that matter" if matters.any() else ""
            print(f"  {name:22s} middle {np.median(rows_of[:, at]):6.2f}  found {found.mean():4.0%}  {part}")


if __name__ == "__main__":
    main()
