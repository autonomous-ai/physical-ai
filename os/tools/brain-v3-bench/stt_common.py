"""Desk trial 6 (speech to text, open models against Deepgram): what every arm shares. Python's own library
only.

A set is a folder of 16 kHz mono 16-bit WAV clips with a `manifest.tsv`:
file, voice, kind, text, speech_end_s (the end of speech in the clip, in seconds). `kind` is the line's kind
(`bare` and `hey` are calls, "Lamp, ..." and "Hey Lamp, ..."; anything else is not). The clips and their
texts stay on the machine that holds them: only the numbers `stt_score.py` prints leave it.

Each arm writes one TSV: file, hyp, first_s, final_s, compute_s, with first_s and final_s in audio time from
the clip's start: when the first words came out, and when the last did (a batch arm: when its transcript was
done).

Streaming is emulated in real time on one stream ([`Clock`]): chunk i becomes available when its last sample
would have arrived, its work starts when it is available and the chunk before it is done, and takes what it
took on this machine. So an output's time is when it would have appeared had the clip been played live.
After the last sample an arm may flush at once. A service streamed over the network (Deepgram) is fed in
real time instead, and its times are the replies' arrival.
"""
import csv
import sys
from pathlib import Path

FIELDS = ("file", "hyp", "first_s", "final_s", "compute_s")


def manifest(folder):
    """The set's lines, as dicts, in the manifest's order."""
    with open(Path(folder) / "manifest.tsv", encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


class Clock:
    """The emulated real-time clock for one stream."""

    def __init__(self):
        self.done = 0.0

    def step(self, available_s, compute_s):
        """When work on a chunk available at `available_s` that took `compute_s` is done."""
        self.done = max(self.done, available_s) + compute_s
        return self.done


def seconds(value):
    """A time as the TSV keeps it: 3 decimals, or empty for none."""
    return "" if value is None else f"{value:.3f}"


def write(path, rows):
    """An arm's results, one row a clip."""
    with open(path, "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(FIELDS)
        for r in rows:
            w.writerow(r)
    print(f"wrote {len(rows)} rows to {path}", file=sys.stderr)
