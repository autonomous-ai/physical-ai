"""Stop words a real lamp recorded over its own voice: how loud each was before and after the
canceller, and what each model scores. Prints numbers only.

    python real.py PRE.pcm POST.pcm TIMES.tsv NAME=MODEL.onnx [NAME=MODEL.onnx ...]

PRE and POST are raw 16-bit 16 kHz mono, from the same moment (`pai-voice ...
--diagnostics` writes `pre_aec.pcm16le` and `post_aec.pcm16le`). TIMES has a
line for each word: its name, its start and its end in seconds into them.

A model's score moves with where its 40 ms steps fall, by up to 0.4 (hear-m2,
24 December 2026), so each word is scored at four shifts of 10 ms: the best
score, and at how many of the four it reaches 0.7. "Lamp alone" is everything
more than 2 s from a listed word.
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

from evaluate import Model, seen_until
from features import FrontEnd, stacks
from hearing import hearings
from mix import FULL, RATE
from store import CACHE

SHIFTS = [0, 160, 320, 480]


def level(sound: np.ndarray, start: float, end: float) -> float:
    """dBFS of the loudest 50 ms between two times."""
    x = sound[int(start * RATE) : int(end * RATE)]
    x = x[: len(x) // 800 * 800].reshape(-1, 800)
    return float(10 * np.log10((x**2).mean(axis=1).max() / FULL**2 + 1e-9)) if len(x) else -90.0


def main() -> None:
    pre, post = (np.fromfile(path, "<i2").astype(np.float32) for path in sys.argv[1:3])
    words = [(n, float(a), float(b)) for n, a, b in (line.split("\t")[:3] for line in Path(sys.argv[3]).read_text().splitlines() if line.strip())]
    models = {n: Model(Path(p)) for n, p in (m.split("=", 1) for m in sys.argv[4:])}
    front = FrontEnd(CACHE / "oww", threads=4)
    # Two grids of 80 ms, 40 ms apart, are the lamp's; each shift is such a pair.
    scores = {n: [] for n in models}
    for shift in SHIFTS:
        grids = [stacks(front.of(post[shift + half :])) for half in (0, 640)]
        for name, model in models.items():
            scores[name].append([(seen_until(np.arange(len(x))) + (shift + half) / RATE, model.scores(x)) for x, half in zip(grids, (0, 640))])
    print("word\tbefore\tafter\t1s_before_it\t" + "\t".join(models))
    for word, start, end in words:
        row = [word, f"{level(pre, start, end):.0f}", f"{level(post, start, end):.0f}", f"{level(post, max(0, start - 1), start):.0f}"]
        for name in models:
            best = [max(s[(t >= start) & (t <= end + 1)].max(initial=0) for t, s in grids) for grids in scores[name]]
            row.append(f"{max(best):.2f} ({sum(b >= 0.7 for b in best)} of 4)")
        print("\t".join(row))
    for name in models:
        t, s = scores[name][0][0]
        away = np.all([(t < start - 2) | (t > end + 2) for _, start, end in words], axis=0) if words else np.ones(len(t), bool)
        print(f"lamp alone, {name}: {len(hearings(np.where(away, s, 0), 0.7, 1))} false at 0.7 in {away.sum() * 0.08 / 60:.1f} min, highest {s[away].max(initial=0):.2f}")


if __name__ == "__main__":
    main()
