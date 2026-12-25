"""Two stop models, one on each output of the canceller, their sums averaged, beside one model on what `pai-stop` gets today.

    python both.py AFTER.wav LINEAR.wav TIMES.tsv NAME=AFTER.onnx[,LINEAR.onnx] [NAME=...]

AFTER and LINEAR are 16 kHz, one channel, 16 bits, from the same moment: a
`pai-audio replay-aec … --linear-output` bundle's `aec_only` and `aec_linear`
segments, or `cancel`'s files as WAV. TIMES has a line for each word: its
name, its start and its end in seconds into them; it may be empty. A NAME
with one model hears AFTER alone. Prints numbers only.

Steps are every 40 ms, as `pai-stop`'s. A word is heard when the score
reaches the bar from its start to 1 s after its end; everything more than 2 s
from a listed word is the lamp alone, or whatever else was in the room.
"""

from __future__ import annotations

import sys
import wave
from pathlib import Path

import numpy as np

from evaluate import Model, seen_until
from features import WINDOW, FrontEnd, stacks
from mix import RATE
from store import CACHE

BARS = (0.7, 0.8, 0.9)
HALF = RATE // 25


def read(path: str) -> np.ndarray:
    with wave.open(path) as w:
        assert (w.getnchannels(), w.getsampwidth(), w.getframerate()) == (1, 2, RATE), path
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32)


def total(scores: np.ndarray) -> np.ndarray:
    s = np.clip(scores.astype(np.float64), 1e-7, 1 - 1e-7)
    return np.log(s / (1 - s))


def main() -> None:
    sounds = [np.concatenate([np.zeros(WINDOW, np.float32), read(path)]) for path in sys.argv[1:3]]
    words = [(n, float(a), float(b)) for n, a, b in (line.split("\t")[:3] for line in Path(sys.argv[3]).read_text().splitlines() if line.strip())]
    front = FrontEnd(CACHE / "oww", threads=4)
    grids = [[stacks(front.of(sound[half:])) for half in (0, HALF)] for sound in sounds]
    steps = min(len(x) for grid in grids for x in grid)
    # The two grids of 80 ms laid into each other, in the order they come.
    t = (seen_until(np.arange(steps))[:, None] + np.array([0, HALF / RATE]) - WINDOW / RATE).ravel()
    away = np.all([(t < start - 2) | (t > end + 2) for _, start, end in words], axis=0) if words else np.ones(len(t), bool)
    for name, given in (a.split("=", 1) for a in sys.argv[4:]):
        models = [Model(Path(path)) for path in given.split(",")]
        sums = [np.stack([total(m.scores(x[:steps])) for x in grid], axis=1).ravel() for m, grid in zip(models, grids)]
        score = 1 / (1 + np.exp(-np.mean(sums, axis=0)))
        best = [score[(t >= start) & (t <= end + 1)].max(initial=0) for _, start, end in words]
        false = []
        for bar in BARS:
            at = t[away & (score >= bar)]
            false.append(int(len(at) > 0) + int((np.diff(at) > 1).sum()))
        print(f"{name}: heard at {'/'.join(map(str, BARS))}: {'/'.join(str(sum(b >= bar for b in best)) for bar in BARS)} of {len(words)}; "
              f"elsewhere {'/'.join(map(str, false))} in {away.sum() * 0.04 / 60:.1f} min; each word: {' '.join(f'{b:.2f}' for b in best)}")


if __name__ == "__main__":
    main()
