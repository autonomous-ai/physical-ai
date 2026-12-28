"""Opportunities for a raised hand, from the bus only. No identities, pictures or words.

python3 -B -I looks.py PATH [PATH ...]   # bus.jsonl or its folder, plain or gzip
The bar, before the count: at least 90% of near starts with 1.5 s continuously
near should fit six looks. A gap over 700 ms breaks the hand track even if the
person stayed. Missing messages also look like a gap. No verdict below 100 starts.
These are overlapping opportunities, not independent trials or NPU answers.
"""
import argparse
import base64
import collections
import gzip
import json
from pathlib import Path

FACES = "humans/faces/tracked"
GESTURES = "humans/gestures"
TRACK = "humans/hands/tracked"
TOPICS = (FACES, GESTURES, TRACK)
# pai-msgs SOMEONE_TALL and pai-eyes gestures::{HAND_GONE_US, HOLD_LOOKS}.
NEAR, GAP_MS, LOOKS = 0.10, 700, 6
SPAN_MS = 1500


def rows(path, counts):
    with path.open("rb") as raw:
        packed = raw.read(2) == b"\x1f\x8b"
    wanted = [b'"' + topic.encode() + b'"' for topic in TOPICS]
    with (gzip.open if packed else open)(path, "rb") as stream:
        for line in stream:
            if not any(key in line for key in wanted):
                continue
            try:
                row = json.loads(line)
                if "header" in row:
                    header = row["header"]
                    topic, at = header["topic"], header["at_unix_ms"]
                    body = json.loads(base64.b64decode(row["payload_b64"]))
                else:
                    topic, at, body = row["t"], row["at"], row["b"]
                if topic == FACES:
                    near = any(f["ymax"] - f["ymin"] >= NEAR - 1e-7 for f in body["faces"])
                    yield int(at), near
                elif topic == GESTURES and body.get("kind") == "raised_hand":
                    counts["raised"] += 1
                elif topic == TRACK:
                    counts["computer tracking messages"] += 1
            except (ValueError, KeyError, TypeError, AttributeError):
                counts["unreadable"] += 1


def measure(looks, counts):
    # Do not bridge files, clock reversals, lost hands or a missing near face.
    pending = collections.deque()
    last = None
    for at, near in looks:
        counts["looks"] += 1
        if last is not None and not 0 < at - last <= GAP_MS:
            counts["gaps or restarts"] += 1
            pending.clear()
        last = at
        if not near:
            pending.clear()
            continue
        counts["near"] += 1
        pending.append(at)
        while at - pending[0] >= SPAN_MS:
            start = pending.popleft()
            counts["continuous starts"] += 1
            if len(pending) >= LOOKS - 1 and pending[LOOKS - 2] - start <= SPAN_MS:
                counts["fit six"] += 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path)
    counts = collections.Counter()
    files = set()
    for path in parser.parse_args().paths:
        if path.is_dir():
            path = next((p for p in (path / "bus.jsonl", path / "bus.jsonl.gz") if p.is_file()), None)
            if path is None:
                parser.error("folder has no bus.jsonl or bus.jsonl.gz")
        files.add(path.resolve())
    for path in sorted(files):
        measure(rows(path, counts), counts)
    for key in ("looks", "near", "gaps or restarts", "continuous starts", "fit six",
                "raised", "computer tracking messages", "unreadable"):
        print(key, counts[key])
    if not counts["looks"]:
        parser.error("no readable humans/faces/tracked messages")
    starts = counts["continuous starts"]
    if starts:
        print("six in 1.5 s among continuous starts %.1f%%" % (100 * counts["fit six"] / starts))
    if starts < 100 or counts["unreadable"]:
        print("no verdict")
    else:
        print("opportunity bar", "met" if counts["fit six"] * 10 >= starts * 9 else "missed")


if __name__ == "__main__":
    main()
