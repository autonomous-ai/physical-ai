#!/usr/bin/env python3
"""own_voice.py LINES_OF SILERO.onnx CASES.jsonl[.gz] RECORDING... : how often does the ear begin a line at the lamp's own voice?

As played.py, but the other way round: of the lines that begin while the speaker sounds (`speaker/played` in the recording) and no clip of
CASES was played, how many are there with the older detector alone and with Silero beside it, and how many are under 0.25 s. No words."""
import gzip, json, os, sys, tempfile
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
            ways = {"today": lines(tool, raw, own), "both": lines(tool, raw, own, model, "0.05")}
        sounds = set()
        for _, payload in messages(folder, "speaker_played"):
            piece = json.loads(payload)
            if piece.get("level", 0) > 0:
                sounds.update(range(int((piece["start_us"] - begin) / 20_000), int((piece["end_us"] - begin) / 20_000) + 1))
        print(f"\n{os.path.basename(folder)}: its own voice sounds {len(sounds) * 0.02 / 60:.1f} min")
        for way, all_ in ways.items():
            mine = [
                one for one in all_
                if any(block in sounds for block in range(one[0] // 20 - 15, one[0] // 20 + 1))
                and not any(a - unix - 1000 < one[0] < b - unix + 2500 for a, b in clips)
            ]
            at = ", ".join(f"{one[0] / 1000:.1f} s" for one in mine[:30])
            print(f"  {way:6} begins {len(mine)} lines in it with nothing played, {sum(one[1] - one[0] < SHORT_MS for one in mine)} of them under {SHORT_MS} ms: {at}")


if __name__ == "__main__":
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
