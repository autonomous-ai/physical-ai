#!/usr/bin/env python3
"""How far each line rises over the quiet in the base's microphone and in the head's, for whoever reads both.

    rise.py MIC1.raw MIC2.raw LINES.tsv > OUT.tsv

Both sounds: 16 kHz, one channel, 16 bits, of the same time. LINES: from_ms<TAB>to_ms, further columns are kept.
Rise: the louder third of the line's 100 ms pieces over the middle of all pieces with no line near them, in dB.
Numbers only: it reads no words and writes no sound."""
import array
import math
import sys


def db(piece):
    return 10 * math.log10(max(1e-3, sum(x * x for x in piece) / len(piece)) / 32768**2)


def main(base, head, lines):
    rows = [row.split("\t") for row in open(lines).read().splitlines() if row[:1].isdigit()]
    near = {i for a, b, *_ in rows for i in range(int(a) // 100 - 3, int(b) // 100 + 4)}
    rises = []
    for path in (base, head):
        sound = array.array("h", open(path, "rb").read())
        loud = [db(sound[i : i + 1600]) for i in range(0, len(sound) - 1600, 1600)]
        quiet = sorted(x for i, x in enumerate(loud) if i not in near)
        floor = quiet[len(quiet) // 2]
        line = lambda a, b: sorted(loud[int(a) // 100 : int(b) // 100 + 1])
        rises.append([(lambda v: v[int(len(v) * 0.7)] - floor if v else float("nan"))(line(a, b)) for a, b, *_ in rows])
    print("from_ms\tto_ms\trise_base_db\trise_head_db")
    for row, one, two in zip(rows, *rises):
        print("\t".join([*row[:2], f"{one:.1f}", f"{two:.1f}", *row[2:]]))


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
