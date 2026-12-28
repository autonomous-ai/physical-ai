#!/usr/bin/env python3
"""Which played stops did the lamp's own `pai-stop` catch, one by one? To lay beside a bench that hears the same recording. No model, no lamp.

    python3 -B live.py RECORDING PLAYED.jsonl [PLAYED.jsonl...]
    python3 -B live.py --try

RECORDING holds `stop_heard.jsonl` and, for the way each miss went, `mic2_over_voice.jsonl` and `diagnostics.jsonl` (each may be `.gz`).
PLAYED has a row for each clip: `kind`, `start` and `end`, in seconds or milliseconds since 1970. A stop is caught if `stop/heard` came between
its first sound and 0.9 s behind its clip. Prints numbers alone: 1 caught, 0 not, in the order they were played."""
import base64
import gzip
import json
import os
import re
import sys
import tempfile

BEHIND_MS = 900


def rows(path):
    if not os.path.exists(path):
        path += ".gz"
    if os.path.exists(path):
        with gzip.open(path, "rt") if path.endswith(".gz") else open(path) as lines:
            yield from lines


def said(path, source=None):
    for line in rows(path):
        one = json.loads(line)
        if "header" in one and source in (None, one["header"].get("source")):
            yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))


def stops(path):
    for line in rows(path):
        one = json.loads(line)
        if one.get("kind") == "stop" and "start" in one:
            by = 1000 if one["start"] < 1e11 else 1
            yield one["start"] * by, one["end"] * by


def caught(stops, hits):
    return [any(a - 100 <= at <= b + BEHIND_MS for at in hits) for a, b in stops]


def main(folder, lists):
    hits = [at for at, _ in said(f"{folder}/stop_heard.jsonl")]
    blocks = []
    for line in rows(f"{folder}/mic2_over_voice.jsonl"):
        if seq := re.search(r'"seq":\s*(\d+)', line[:400]):
            blocks.append((int(re.search(r'"at_unix_ms":\s*(\d+)', line[:400])[1]), int(seq[1])))
    ear = [{one["key"]: one["value"] for one in body["values"]} for _, body in said(f"{folder}/diagnostics.jsonl", "stop")]
    for path in lists:
        there = [one for one in stops(path) if not blocks or blocks[0][0] < one[0] < blocks[-1][0]]
        got = caught(there, hits)
        print(f"{os.path.basename(path)}: {sum(got)} of {len(got)} caught: {''.join(str(int(one)) for one in got)}")
    print(f"sound: {len(blocks)} blocks, {sum(b != a + 1 for (_, a), (_, b) in zip(blocks, blocks[1:]))} gaps; the program's own count: "
          + (f"{sum(int(one.get('sound_lost', 0)) for one in ear)} lost in {len(ear)} reports" if ear else "not recorded"))


def tried():
    with tempfile.TemporaryDirectory() as folder:
        with open(f"{folder}/stop_heard.jsonl", "w") as file:
            for at in (1_798_000_001_500, 1_798_000_013_000):
                file.write(json.dumps(dict(header=dict(at_unix_ms=at), payload_b64=base64.b64encode(b"{}").decode())) + "\n")
        with open(f"{folder}/played.jsonl", "w") as file:
            for one in (dict(kind="stop", start=1_798_000_000.0, end=1_798_000_001.0), dict(kind="ask", start=1, end=2),
                        dict(kind="stop", start=1_798_000_010_000, end=1_798_000_012_000)):
                file.write(json.dumps(one) + "\n")
        got = caught(stops(f"{folder}/played.jsonl"), [at for at, _ in said(f"{folder}/stop_heard.jsonl")])
    # The second came 1.0 s behind its clip.
    assert got == [True, False], got
    print("OK")


if __name__ == "__main__":
    tried() if sys.argv[1:] == ["--try"] else main(sys.argv[1], sys.argv[2:])
