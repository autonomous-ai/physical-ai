#!/usr/bin/env python3
"""own_voice.py LINES_OF SILERO.onnx CASES.jsonl[.gz] RECORDING... : how often does the ear begin a line at the lamp's own voice?

As played.py, but the other way round: of the lines that begin while the speaker sounds (`speaker/played` in the recording) and no clip of
CASES was played, how many are there with the older detector alone and with Silero beside it, how many are under 0.25 s, and how many in a
story. Each from four beginnings, as empty.py: one alone proves nothing of a short one. And what was told of whose sound it was. No words."""
import collections, gzip, json, os, statistics, sys, tempfile
from empty import BEGINNINGS
from played import clock
from recorded import laid, lines, messages

SHORT_MS = 250  # Reviewer 1's blips of 29 Dec were 60 to 210 ms


def main(tool, model, cases, *folders):
    with (gzip.open if cases.endswith(".gz") else open)(cases, "rt") as stream:
        clips = [(c["from"], c["to"]) for line in stream for c in json.loads(line).get("said") or [] if c.get("from") and c.get("to")]
    for folder in folders:
        with tempfile.TemporaryDirectory() as room:
            raw, own = f"{room}/s", f"{room}/o"
            begin, _ = laid(folder, raw, own)
            if begin is None:
                print(f"{os.path.basename(folder)}: no mic2/audio")
                continue
            unix = clock(folder)
            sound, whose = open(raw, "rb").read(), open(own).read().split("\n")[:-1]
            ways = {"today": [], "19:00": []}
            for skip in BEGINNINGS:
                with open(f"{room}/t", "wb") as part, open(f"{room}/w", "w") as marks:
                    part.write(sound[skip * 640 :]), marks.writelines(f"{one}\n" for one in whose[skip:])
                for way, args in (("today", ()), ("19:00", (model, "0.05"))):
                    ways[way].append([(a + skip * 20, b + skip * 20) for a, b in (one[:2] for one in lines(tool, f"{room}/t", f"{room}/w", *args))])
        sounds = set()
        for _, payload in messages(folder, "speaker_played"):
            piece = json.loads(payload)
            if piece.get("level", 0) > 0:
                sounds.update(range(int((piece["start_us"] - begin) / 20_000), int((piece["end_us"] - begin) / 20_000) + 1))
        print(f"\n{os.path.basename(folder)}: its own voice sounds {len(sounds) * 0.02 / 60:.1f} min")
        # A story is what sounds for ten seconds and more, with no gap over a second in it (Reviewer 1's cut, 29 Dec).
        stories, run = set(), []
        for block in sorted(sounds) + [float("inf")]:
            if run and block - run[-1] > 50:
                if run[-1] - run[0] >= 500:
                    stories.update(range(run[0], run[-1] + 1))
                run = []
            run.append(block)
        print(f"  of that in stories {len(stories & sounds) * 0.02 / 60:.1f} min")
        for way, all_ in ways.items():
            mine = [
                [
                    one for one in begun
                    if any(block in sounds for block in range(one[0] // 20 - 15, one[0] // 20 + 1))
                    and not any(a - unix - 1000 < one[0] < b - unix + 2500 for a, b in clips)
                ]
                for begun in all_
            ]
            told = lambda some: f"{statistics.median(map(len, some)):.0f} {[len(one) for one in some]}"
            print(f"  {way:6} begins at it with nothing played: {told(mine)}, under {SHORT_MS} ms {told([[one for one in begun if one[1] - one[0] < SHORT_MS] for begun in mine])}, "
                  f"in stories {told([[one for one in begun if one[0] // 20 in stories] for begun in mine])}")
            if way == "today":
                # What was said of whose sound it is, from 0.3 s before each until its end: the ear begins a line only where it's told "not mine".
                kinds = collections.Counter()
                for a, b in mine[0]:
                    marks = whose[max(0, a // 20 - 15) : b // 20 + 1]
                    kinds["told as somebody's within its own voice" if "yes" in marks and "no" in marks else "told as somebody's throughout" if "no" in marks else "nobody said whose" if "-" in marks else "told as its own"] += 1
                print("         " + (" · ".join(f"{n} {kind}" for kind, n in kinds.most_common()) or "none"))


if __name__ == "__main__":
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
