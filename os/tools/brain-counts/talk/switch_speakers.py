#!/usr/bin/env python3
"""#13006. Read saved bus.jsonl files, one recording at a time. No words or IDs out.
python3 -I switch_speakers.py RUN_OR_FILE ...
Without paths, select recordings overlapping 27 Dec 2026, 21:10–21:22 (+07).
Rows compare each turn_skills call with the last answered line and the preceding
turn_skills line in that recording. Neither reference proves who authorized a
change. Same voice is temporary similarity only. Never pair by time proximity.
"""
import argparse
import json
from collections import Counter
from datetime import datetime, timedelta, timezone
from pathlib import Path

ZONE = timezone(timedelta(hours=7))


def compare(a, b):
    if a is None or b is None:
        return "unknown"
    return "same" if a == b else "different"


def read(rows):
    # Use facts as of the actor taking the call. A later face correction cannot
    # have informed an earlier act. Keep only the evidence, never the words.
    voices, faces, replies, asked, calls = {}, {}, [], {}, {}
    previous = None
    for row in rows:
        topic, b = row.get("t"), row.get("b") or {}
        if topic == "hearing/line" and b.get("final"):
            voices[b["line"]] = (b.get("sound") or {}).get("voice")
        elif topic == "world/state":
            for e in (b.get("happened") or {}).get("entries", []):
                if e.get("heard") and e.get("ref"):
                    line = e["ref"]
                    faces[line] = (e.get("face") or {}).get("n")
                    v = (e["heard"].get("sound") or {}).get("voice")
                    if v is not None:
                        voices[line] = v
        elif topic == "voice/line" and b.get("answers") and b.get("source") == "reply":
            replies.append(b["answers"])
        elif topic in ("act/turns", "act/progress") and b.get("asked_by"):
            line = b["asked_by"]
            prior = next((ref for ref in reversed(replies) if ref != line), None)
            refs = (line, prior, previous)
            asked.setdefault(b["id"], (line, prior, previous,
                                       {k: voices.get(k) for k in refs},
                                       {k: faces.get(k) for k in refs}))
        if topic == "act/progress" and b.get("what") == "turn_skills":
            if b.get("status") in ("done", "failed", "stopped"):
                if b["id"] not in calls:
                    calls[b["id"]] = (row["at"], b["status"], len(b.get("changes") or []))
                    previous = asked[b["id"]][0] if b["id"] in asked else None
    for key, (at, status, changes) in calls.items():
        line, prior, last_call, v, f = asked.get(key, (None, None, None, {}, {}))

        def pair(ref):
            if not ref or not line:
                return "unlinked"
            if ref == line:
                return "same-line"
            # A different face number by itself does not establish a different person.
            return compare(f.get(ref), f.get(line)) + "/" + compare(v.get(ref), v.get(line))

        when = datetime.fromtimestamp(at / 1000, ZONE).strftime("%m-%d %H:%M:%S")
        yield (when, status, changes, f.get(line) is not None, v.get(line) is not None, pair(prior), pair(last_call))


def recording(path):
    if not path.exists():
        path = Path.home() / "lamp-camera" / path
    if path.is_dir():
        path = path / "bus.jsonl"
    with path.open(encoding="utf-8", errors="replace") as source:
        for line_no, line in enumerate(source, 1):
            if not line.strip():
                continue
            try:
                yield json.loads(line)
            except json.JSONDecodeError:
                raise SystemExit(f"Malformed row {line_no}, count incomplete") from None


def evening(folder):
    start = datetime(2026, 12, 27, 21, 10, tzinfo=ZONE).timestamp() * 1000
    end = start + 12 * 60_000
    for path in sorted(folder.glob("*/bus.jsonl")):
        # Only inspect the ends of unrelated recordings.
        with path.open("rb") as stream:
            first = next((line for line in stream if line.strip()), None)
            if not first:
                continue
            size = stream.seek(0, 2)
            stream.seek(max(0, size - 512 * 1024))
            tail = stream.read().rstrip().splitlines()
        try:
            begin, finish = json.loads(first)["at"], json.loads(tail[-1])["at"]
        except (KeyError, ValueError, IndexError):
            print("Recording with unreadable first or last row skipped")
            continue
        if begin <= end and finish >= start:
            yield path


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="*", type=Path)
    paths = parser.parse_args().files or list(evening(Path.home() / "lamp-camera"))
    if not paths:
        raise SystemExit("No matching recording. Supply a run directory or bus.jsonl.")
    counts = Counter()
    print("run time(+07) status change_records face_n? voice? vs_reply(face#/voice) vs_previous_call(face#/voice)")
    for n, path in enumerate(paths, 1):
        for item in read(recording(path)):
            print(n, *item)
            counts[item[1]] += 1
    print("Call counts, including reads. No inference of consent.", dict(counts))
