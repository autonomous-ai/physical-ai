#!/usr/bin/env python3
"""likely.py LINES_OF SILERO.onnx MADE [SHORT] : of the lines the ear begins, in how many a voice is likely at some time, and how soon after
their beginning. MADE is a folder that make.py has filled (w/ and truth.tsv), SHORT the one with near.raw, far30.raw and far.raw and their
tables that short.py takes. LINES_OF is `pai-hear`'s example `lines_of`; its `scores` say how sure Silero is, each 10 ms. The bar is Silero's
middle, `speech::LIKELY`, with 0.35 and 0.65 beside it. No words, no sound.

likely.py --recorded LINES_OF SILERO.onnx CASES.jsonl[.gz] RECORDING... : the same on a lamp, for the lines that begin while it talks or in a
pause of that (`speaker/played`): those of the clips in CASES, and those of nobody. Each from four beginnings, as in empty.py."""
import collections, csv, gzip, json, os, statistics, subprocess, sys, tempfile, wave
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
    for block in range(max(0, first - KEPT), min(len(scores), line[2] // 10 + 1)):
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


def recorded(tool, model, cases, *folders):
    from empty import BEGINNINGS
    from played import clock
    from recorded import laid, messages

    with (gzip.open if cases.endswith(".gz") else open)(cases, "rt") as stream:
        clips = [(one["from"], one["to"]) for line in stream for one in json.loads(line).get("said") or [] if one.get("from") and one.get("to")]
    for folder in folders:
        with tempfile.TemporaryDirectory() as room:
            begin, long = laid(folder, f"{room}/s", f"{room}/o")
            if begin is None:
                print(f"{os.path.basename(folder)}: no mic2/audio")
                continue
            unix, talks = clock(folder), set()
            for _, payload in messages(folder, "speaker_played"):
                piece = json.loads(payload)
                if piece.get("level", 0) > 0:
                    # A pause between two of its sentences is of its talk too.
                    talks.update(range(int((piece["start_us"] - begin) / 20_000), int((piece["end_us"] - begin) / 20_000) + 50))
            with open(f"{room}/s", "rb") as sound, open(f"{room}/o") as marks:
                sound, whose = sound.read(), marks.read().splitlines(True)

            def once(skip):
                raw, own = f"{room}/{skip}.raw", f"{room}/{skip}.own"
                with open(raw, "wb") as part, open(own, "w") as marks:
                    part.write(sound[skip * 640 :]), marks.writelines(whose[skip:])
                lines, scores = [tuple(map(int, line.split())) for line in run(tool, raw, own, model)], [float(one) for one in run(tool, raw, own, model, "scores")]
                found, first = {"somebody's": [], "nobody's": []}, set()
                for line in lines:
                    if line[0] // 20 + skip not in talks:
                        continue
                    at = line[0] + skip * 20 + unix
                    of = next((a for a, b in clips if a - 300 < at < b + 300), None)
                    kind = "somebody's" if of else None if any(a - 1000 < at < b + 2500 for a, b in clips) else "nobody's"
                    # Of whoever is heard in pieces, the first one is what the lamp falls silent for.
                    if kind and of not in first:
                        first.update({of} - {None})
                        found[kind].append({bar: soon(line, scores, bar) for bar in BARS})
                return found

            with ThreadPoolExecutor(4) as pool:
                all_ = list(pool.map(once, BEGINNINGS))
        print(f"\n{os.path.basename(folder)}: {long / 60:.1f} min, it talks in {len(talks) * 0.02 / 60:.1f}; each line counted from {len(all_)} beginnings")
        for kind in all_[0]:
            show(f"{kind}, while it talks", len(clips) if kind == "somebody's" else 0, [one for found in all_ for one in found[kind]])


if __name__ == "__main__":
    if sys.argv[1:2] == ["--recorded"] and len(sys.argv) > 5:
        sys.exit(recorded(*sys.argv[2:]))
    if len(sys.argv) not in (4, 5):
        sys.exit(__doc__)
    main(*sys.argv[1:])
