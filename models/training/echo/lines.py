"""What pai-stop and pai-name hear of the lines played over a recorded pair.

    python lines.py PAIR_DIR WORK_DIR OUT_DIR LINES.tsv METHOD [METHOD ...] [--mic mic2]

After pair.py and cancel.py on the same pair. LINES.tsv: when each line began on
the lamp's wall clock (seconds since 1970), how long it is, `stop` or `name`.
ROOM and MODELS as for score.py; NAME names pai-name's `name_replay` example.

A line is heard when a score from its start to 1 s after its end reaches the bar.
Every other half second (or, for the name, hearing) from the story's second
second on is the lamp's own voice alone. Each method is also set beside the
others at the bar where that is taken at most once.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
from pathlib import Path

import numpy as np
from score import best, times

RATE = 16_000


def name_scores(path: Path) -> np.ndarray:
    """pai-name's best score in each half second."""
    said = subprocess.run([os.environ["NAME"], os.environ["MODELS"], "--scores", str(path)], check=True, capture_output=True, text=True).stdout
    at = np.array([[float(v) for v in m] for m in re.findall(r"\tstep\t(\S+)\t(\S+)", said)])
    out = np.zeros(int(at[:, 0].max() * 2) + 2)
    np.maximum.at(out, (at[:, 0] * 2).astype(int), at[:, 1])
    return out


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("pair", type=Path)
    p.add_argument("work", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("lines", type=Path)
    p.add_argument("methods", nargs="+")
    p.add_argument("--mic", default="mic2")
    a = p.parse_args()
    clock = {k: float(wall) for k, _, wall in (line.split("\t") for line in (a.pair / "times.tsv").read_text().splitlines())}
    cut = int((a.work / f"{a.mic}.cut").read_text()) / RATE
    lines = [line.split("\t") for line in a.lines.read_text().splitlines() if line.strip()]
    lines = [(float(t) - clock["recording"] - cut, float(long), kind) for t, long, kind in lines]
    print("word\tmethod\theard at 0.5/0.7/0.9\tlamp alone taken\theard with at most one of those")
    for kind, scores in (("stop", best), ("name", name_scores)):
        mine = [(t, long) for t, long, k in lines if k == kind]
        for method in a.methods:
            s = scores(a.out / method / f"pair-{a.mic}.mic.wav")
            top = [s[max(0, int(t * 2)) : int((t + long + 1) * 2) + 1].max(initial=0) for t, long in mine]
            alone = s.copy()
            alone[: 4] = 0
            for t, long, _ in lines:
                alone[max(0, int((t - 0.5) * 2)) : int((t + long + 1.5) * 2) + 1] = 0
            bar = next(b for b in np.arange(0.2, 1.01, 0.01) if times(alone, b) <= 1)
            heard = "/".join(str(sum(v >= b for v in top)) for b in (0.5, 0.7, 0.9))
            print(f"{kind}\t{method}\t{heard} of {len(top)}\t{'/'.join(str(times(alone, b)) for b in (0.5, 0.7, 0.9))}\t{sum(v >= bar for v in top)} ({bar:.2f})", flush=True)


if __name__ == "__main__":
    main()
