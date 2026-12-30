#!/usr/bin/env python3
"""Somebody speaks into the lamp's own words. How late does the ear's line begin, and does one begin at all (Hear 2, #13270, 8232559998)?

    into_its_voice.py LINES_OF RECORDING OWN.tsv [--without-the-marks]      numpy and soundfile; reads local files, sends nothing, prints numbers alone

LINES_OF: `pai-hear`'s example of that name. RECORDING: mic2-audio.flac, mic2-over_voice.flac, clock.txt and played-by-mac.jsonl (kind, start, end), a test lamp of 26 December that tells stories while a Mac speaks. OWN.tsv: a line for each 20 ms,
`own` in the second column: what `pai-sound` says of the block. The sound stays on its Mac.
Late is counted from where the line of a question said into silence begins, in the middle: that takes the player's own start out. A line has the 0.3 s before it as well (`LEAD`), so only what's over that is lost.
--without-the-marks: the same sound, no block called its own, to see whether the marks are the cause. "In its words": a fifth and more of the first 0.6 s are blocks that count as the lamp's own. The second column says whether `mic2/over_voice` has speech at that place; whose, it can't say, as the lamp's own scraps are in there too."""
import collections, json, os, statistics, subprocess, sys, tempfile

import numpy as np, soundfile as sf


def main():
    tool, folder, marks = sys.argv[1:4]
    blind = sys.argv[4:] == ["--without-the-marks"]
    clock = open(os.path.join(folder, "clock.txt")).read().split("wall ")[1].split()[0]
    zero = sum(float(x) * k for x, k in zip(clock.split(":"), (3600, 60, 1)))
    said = [json.loads(row) for row in open(os.path.join(folder, "played-by-mac.jsonl"))]
    own = [row.split("\t")[1] for row in open(marks).read().splitlines()[1:]]
    with tempfile.TemporaryDirectory() as hold:
        def lines(name, given):
            raw, tsv = os.path.join(hold, "a.raw"), os.path.join(hold, "own.tsv")
            sf.read(os.path.join(folder, name), dtype="int16")[0].tofile(raw)
            open(tsv, "w").write("\n".join(given) + "\n")
            out = subprocess.run([tool, raw, tsv], capture_output=True, text=True, check=True).stdout
            return [tuple(int(n) / 1000 for n in row.split()) for row in out.splitlines()]
        heard, over = lines("mic2-audio.flac", ["no"] * len(own) if blind else own), lines("mic2-over_voice.flac", ["no"] * len(own))
    mine = np.array([mark == "yes" for mark in own])
    at = lambda wall: (wall + 7 * 3600) % 86400 - zero
    first = lambda some, a, b: next((line for line in some if line[1] > a and line[0] < b), None)
    rows = []
    for one in said:
        a, b = at(one["start"]), at(one["end"])
        rows.append((one["kind"], a, b))
    asks = [(a, first(heard, a + .1, b)) for kind, a, b in rows if kind == "ask"]
    base = statistics.median(line[0] - a for a, line in asks if line and not mine[int((a + .5) / .02):int((a + 1.1) / .02)].any())
    table, late = collections.Counter(), collections.defaultdict(list)
    for kind, a, b in rows:
        on = a + base
        its = [line for line in heard if line[1] > on - .1 and line[0] < b + .2]
        line = next((line for line in its if line[1] - line[0] > .3), its[0] if its else None)
        where = ("questions of 3 s" if kind == "ask" else "a word or three", "in its words" if mine[int(on / .02):int((on + .6) / .02)].mean() >= .2 else "in silence")
        behind = None if line is None else line[0] - on
        table[where, "none" if behind is None else "over 0.5 s" if behind > .5 else "0.3 to 0.5 s" if behind > .3 else "in time"] += 1
        table[where, "over_voice"] += bool(first(over, on + .05, on + .6))
        table[where, "all"] += 1
        if behind is not None:
            late[where].append(behind)
    near = lambda line: any(line[1] > a - .3 and line[0] < b + .6 for _, a, b in rows)
    print(f"lines in all {len(heard)}, of them at no place where the Mac spoke: {sum(not near(line) for line in heard)}")
    print(f"the player's own start, taken out: {base:.2f} s\n\n| | said | no line | begun over 0.5 s late | 0.3 to 0.5 s | in time | late, the middle · the most | speech at that place in over_voice |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for where in sorted({key[0] for key in table}):
        n = lambda what: table[where, what]
        told = f"{statistics.median(late[where]):.2f} · {max(late[where]):.2f} s" if late[where] else ""
        print(f"| {', '.join(where)} | {n('all')} | {n('none')} | {n('over 0.5 s')} | {n('0.3 to 0.5 s')} | {n('in time')} | {told} | {n('over_voice')} |")


if __name__ == "__main__":
    main() if len(sys.argv) == 4 or sys.argv[4:] == ["--without-the-marks"] else sys.exit(__doc__)
