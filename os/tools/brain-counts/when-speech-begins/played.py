#!/usr/bin/env python3
"""played.py LINES_OF SILERO.onnx CASES.jsonl[.gz] RECORDING... : of each clip that was played, does the ear have a line for it?

By the older detector alone and with Silero beside it. CASES is a list's own file: `said` with `from` and `to` in Unix ms for each clip; a
RECORDING a folder with mic2_audio.jsonl[.gz], as for recorded.py. Prints the clips by the case's id, how loud each was over the quiet before
it, whose sound that was, and how sure Silero was at most; and the sums. No words, no sound."""
import array, collections, gzip, json, math, os, subprocess, sys, tempfile
from recorded import laid, lines


def clock(folder):
    """Unix ms of the recording's first block."""
    path = next(p for p in (f"{folder}/mic2_audio.jsonl", f"{folder}/mic2_audio.jsonl.gz") if os.path.exists(p))
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as stream:
        return next(json.loads(line)["header"]["at_unix_ms"] for line in stream if '"header"' in line)


def main(tool, model, cases, *folders):
    clips = []
    with (gzip.open if cases.endswith(".gz") else open)(cases, "rt") as stream:
        for line in stream:
            case = json.loads(line)
            for k, clip in enumerate(case.get("said") or []):
                if clip.get("from") and clip.get("to"):
                    clips.append((f"{case.get('id')}/{k}", clip["from"], clip["to"]))
    sums, seen = collections.Counter(), 0
    for folder in folders:
        with tempfile.TemporaryDirectory() as room:
            raw, own = f"{room}/s", f"{room}/o"
            begin, long = laid(folder, raw, own)
            if begin is None:
                print(f"{os.path.basename(folder)}: no mic2/audio")
                continue
            unix = clock(folder)
            ways = {"today": lines(tool, raw, own), "both": lines(tool, raw, own, model, "0.05")}
            sure = [float(s) for s in subprocess.run([tool, raw, own, model, "scores"], check=True, capture_output=True, text=True).stdout.split()]
            sound, whose = array.array("h", open(raw, "rb").read()), open(own).read().split()
        level = lambda a, b: 20 * math.log10(max(1, math.sqrt(sum(x * x for x in sound[max(0, int(a * 16)) : int(b * 16)]) / max(1, int((b - a) * 16)))) / 32768)
        for name, since, to in clips:
            a, b = since - unix, to - unix
            if a < 1_000 or b > long * 1000:
                continue
            seen += 1
            has = {way: any(one[0] < b + 300 and one[1] > a for one in all_) for way, all_ in ways.items()}
            sums.update([f"today {has['today']}, both {has['both']}"])
            mine = whose[int(a / 20) : int(b / 20) + 1]
            print(
                f"{name:24} today {'line' if has['today'] else '-':5} both {'line' if has['both'] else '-':5} {level(a, b):4.0f} dBFS, before it {level(a - 1000, a - 200):4.0f}"
                f" | the lamp's own {mine.count('yes')}, somebody's {mine.count('no')}, not known {mine.count('-')} | Silero at most {max(sure[int(a / 10) : int(b / 10) + 1] or [0]):.2f}"
            )
    print(f"\n{seen} of {len(clips)} clips lie in these recordings:", dict(sorted(sums.items())))


if __name__ == "__main__":
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
