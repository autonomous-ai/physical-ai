"""What pai-stop hears of a story's lines, and of the lamp alone, for each canceller's output.

    python night.py PAIRS_DIR WORK_DIR ALONE METHOD [METHOD ...]

PAIRS_DIR/NAME holds times.tsv and lines.jsonl (one line each: `kind`, `start`, `end`, on the
lamp's wall clock); ALONE is the pair with nobody over the lamp. WORK_DIR/NAME holds what pair.py
and cancel.py made: work/ and out/METHOD/. ROOM and MODELS as for score.py. The lamp alone is
ALONE, and in the others all that is over 0.3 s before a line and over 1.5 s after it.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from score import best, times

BARS = (0.5, 0.7, 0.9)


def main() -> None:
    pairs, work, alone, methods = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4:]
    names = [alone, *sorted(p.parent.name for p in pairs.glob("*/lines.jsonl"))]
    for method in methods:
        top, own, seconds = [], [], 0.0
        for name in names:
            s = best(work / name / "out" / method / "pair-mic2.mic.wav").copy()
            keep = np.ones(len(s), bool)
            keep[:4] = False
            if name != alone:
                clock = {k: float(w) for k, _, w in (x.split("\t") for x in (pairs / name / "times.tsv").read_text().splitlines())}
                began = clock["recording"] + int((work / name / "work" / "mic2.cut").read_text()) / 16_000
                for line in map(json.loads, (pairs / name / "lines.jsonl").read_text().splitlines()):
                    a, b = line["start"] - began, line["end"] - began
                    keep[max(0, int((a - 0.3) * 2)) : int((b + 1.5) * 2) + 1] = False
                    if line["kind"] == "stop":
                        top.append(s[int(a * 2) : int((b + 1) * 2) + 1].max(initial=0))
            own.append(s * keep)
            seconds += keep.sum() / 2
        heard = "/".join(str(int((np.array(top) >= b).sum())) for b in BARS)
        taken = "/".join(str(sum(times(s, b) for s in own)) for b in BARS)
        print(f"{method}\theard at 0.5/0.7/0.9: {heard} of {len(top)}\tits own voice taken in {seconds:.0f} s: {taken}")


if __name__ == "__main__":
    main()
