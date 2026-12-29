#!/usr/bin/env python3
"""likely.py LINES_OF SILERO.onnx MADE [SHORT] : of the lines the ear begins, in how many a voice is likely at some time, and how soon after
their beginning. MADE is a folder that make.py has filled (w/ and truth.tsv), SHORT the one with near.raw, far30.raw and far.raw and their
tables that short.py takes. LINES_OF is `pai-hear`'s example `lines_of`; its `scores` say how sure Silero is, each 10 ms. The bar is Silero's
middle, `speech::LIKELY`, with 0.35 and 0.65 beside it. No words, no sound."""
import collections, csv, os, statistics, subprocess, sys, tempfile, wave
from concurrent.futures import ThreadPoolExecutor

BARS = (0.35, 0.5, 0.65)
KEPT = 30  # blocks of 10 ms that a line takes along from before it is noticed


def run(tool, *args):
    return subprocess.run([tool, *args], check=True, capture_output=True, text=True).stdout.split("\n")[:-1]


def heard(tool, model, raw, room):
    """The lines of one recording in which the lamp is silent, and how sure Silero was of each 10 ms."""
    own = os.path.join(room, "no")
    return [tuple(map(int, line.split())) for line in run(tool, raw, own, model)], [float(one) for one in run(tool, raw, own, model, "scores")]


def soon(line, scores, bar):
    """ms from the line's first speech to where a voice is likely in it, 0 if it was before; None if it never is."""
    first = line[0] // 10
    for block in range(max(0, first - KEPT), min(len(scores), line[1] // 10 + 1)):
        if scores[block] >= bar:
            return max(0, (block + 1 - first) * 10)
    return None


def show(name, clips, lines):
    told = []
    for bar in BARS:
        got = sorted(one[bar] for one in lines if one[bar] is not None)
        told.append(f"{bar}: {len(got)}" + (f", {statistics.median(got):.0f} ms, nine in ten {got[-(-9 * len(got) // 10) - 1]}" if got else ""))
    print(f"{name:52} {clips:4} clips {len(lines):4} lines | " + " | ".join(told), flush=True)


def main(tool, model, made, short=None):
    with tempfile.TemporaryDirectory() as room:
        with open(f"{room}/no", "w") as own:
            own.write("no\n" * 60_000)

        def clip(row):
            name, kind, at = row
            raw = f"{room}/{name}.raw"
            with wave.open(f"{made}/w/{name}.wav") as sound, open(raw, "wb") as out:
                out.write(sound.readframes(sound.getnframes()))
            lines, scores = heard(tool, model, raw, room)
            if at:
                lines = [line for line in lines if line[1] > float(at) * 1000 + 100][:1]
            return kind, [{bar: soon(line, scores, bar) for bar in BARS} for line in lines]

        with open(f"{made}/truth.tsv") as truth:
            rows = [line.rstrip("\n").split("\t") for line in truth]
        kinds, clips = collections.OrderedDict(), collections.Counter()
        with ThreadPoolExecutor(4) as pool:
            for kind, lines in pool.map(clip, [row for row in rows if not row[1].startswith("over: ")]):
                kinds.setdefault(kind, []).extend(lines)
                clips[kind] += 1
        for kind, lines in kinds.items():
            show(kind, clips[kind], lines)
        for name in ("near", "far30", "far") if short else ():
            lines, scores = heard(tool, model, f"{short}/{name}.raw", room)
            with open(f"{short}/{name}.csv") as table:
                words = [(int(row["at_ms"]), int(row["at_ms"]) + int(row["long_ms"])) for row in csv.DictReader(table)]
            found = [next((line for line in lines if line[0] < end and line[1] > at), None) for at, end in words]
            show(f"short words, {name}", len(words), [{bar: soon(line, scores, bar) for bar in BARS} for line in found if line])


if __name__ == "__main__":
    if len(sys.argv) not in (4, 5):
        sys.exit(__doc__)
    main(*sys.argv[1:])
