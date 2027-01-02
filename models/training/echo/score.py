"""What pai-stop's own listener hears in each canceller's output.

    python score.py SCENES_DIR OUT_DIR METHOD [METHOD ...]

ROOM names pai-stop's `room` example and MODELS its folder of front-end models.
A word is heard when the best score of the half seconds from its start to 1 s
after its end reaches the bar; `lamp alone taken` counts how often the lamp's
own voice, with nobody speaking, reaches it. A canceller that leaves more of
everything looks better at a fixed bar, so each is also set beside the others at
the bars where the lamp alone is taken equally often. Also how much of the
lamp's voice is left.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

BARS = (0.5, 0.7, 0.9)
FIRST = 10.0


def sound(path: Path) -> np.ndarray:
    with wave.open(str(path)) as w:
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32)


def best(path: Path) -> np.ndarray:
    """The best score in each half second, kept beside the sound for the next time."""
    kept = path.with_suffix(".scores.npy")
    if kept.exists() and kept.stat().st_mtime > path.stat().st_mtime:
        return np.load(kept)
    n = len(sound(path)) // 16_000
    said = subprocess.run([os.environ["ROOM"], os.environ["MODELS"], str(path), "0", str(n), "scores"], check=True, capture_output=True, text=True).stdout
    scores = np.array([float(x) for x in re.findall(r"^to_s=\S+ dbfs=\S+ best=(\S+)", said, re.M)])
    np.save(kept, scores)
    return scores


def times(scores: np.ndarray, bar: float) -> int:
    """How often it would have taken the sound for a stop: scores within 1 s of each other are one."""
    at = np.flatnonzero(scores >= bar)
    return int(len(at) > 0) + int((np.diff(at) > 2).sum())


def active(x: np.ndarray) -> float:
    p = (x[: len(x) // 320 * 320].reshape(-1, 320) ** 2).mean(axis=1) / 32768**2 + 1e-12
    return float(10 * np.log10(p[p > p.max() * 10**-2.5].mean()))


def main() -> None:
    scenes, out, methods = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    words = [tuple(float(v) for v in line.split("\t")) for line in (scenes / "words.tsv").read_text().splitlines()]
    paths = sorted({p.name.split("-")[0] for p in scenes.glob("*.pcm")})
    print("path\tmethod\theard at 0.5/0.7/0.9\tat 0.7 by dB beside the lamp (0/-5/-10/-15)\tlamp alone taken\theard with at most 1/3/6 of those\tlamp left, dB")
    for path in paths:
        for method in methods:
            files = sorted((out / method).glob(f"{path}-*.mic.wav"))
            if not files:
                continue
            with ThreadPoolExecutor(int(os.environ.get("JOBS", "4"))) as pool:
                scores = {int(f.name.split("-")[-1].split(".")[0]): s for f, s in zip(files, pool.map(best, files))}
                alones = [f.with_name(f.name.replace(".mic.", ".alone.")) for f in files]
                alones = [f for f in alones if f.exists()]
                alone = list(pool.map(best, alones))
            top = [(db, scores[int(n)][int(a * 2) : int((b + 1) * 2) + 1].max()) for n, a, b, db in words if int(n) in scores]
            beside = "/".join(str(sum(s >= 0.7 for db, s in top if db == d)) for d in (0, -5, -10, -15))
            taken = lambda bar: sum(times(s[int(FIRST * 2) :], bar) for s in alone)  # noqa: E731
            false = [taken(bar) for bar in BARS]
            equal = []
            for most in (1, 3, 6):
                bar = next(b for b in np.arange(0.2, 1.001, 0.01) if taken(b) <= most)
                equal.append(f"{sum(s >= bar for _, s in top)} ({bar:.2f})")
            left = [active(sound(f)[160_000:]) - active(sound(out / "none" / f.name)[160_000:]) for f in alones]
            print(f"{path}\t{method}\t{'/'.join(str(sum(s >= bar for _, s in top)) for bar in BARS)} of {len(top)}\t{beside}\t"
                  f"{'/'.join(map(str, false))}\t{' '.join(equal)}\t{np.median(left) if left else float('nan'):.1f}", flush=True)


if __name__ == "__main__":
    main()
