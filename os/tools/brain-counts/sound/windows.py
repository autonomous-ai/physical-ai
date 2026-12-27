"""Offline count of row 16 in reads/who-guesses.md. No words or media leave the reader.

python3 windows.py RUN...    (~/lamp-camera/RUN, directories or bus.jsonl paths)
Counts windows, not people, events or the cause of a sound. A missing speaker
record is not proof of silence. Only compare a continuous recording of one boot.
"""
import argparse
import base64
import bisect
import json
from collections import Counter
from pathlib import Path

# world/src/{lib,view}.rs, msgs/src/sound_classes.rs
TAIL, FRESH, MAX_AGE = 500_000, 3_000_000, 2_000_000
TOPICS = {"voice/state", "voice/playout", "voice/line", "speaker/played", "ears/classes"}
ANCHORS = {"act/request", "act/turns", "act/progress", "call/verdict"}


def read(path, counts):
    offsets, rows = [], []
    with path.open("rb") as recording:
        for raw in recording:
            try:
                row = json.loads(raw)
            except ValueError:
                counts["bad_json"] += 1
                continue
            h = row.get("header", {})
            t = row.get("t", h.get("topic", row.get("topic")))
            b = row.get("b")
            if t in ANCHORS and b and b.get("at_us") and row.get("at"):
                offsets.append(row["at"] * 1000 - b["at_us"])
            if t not in TOPICS:
                continue
            if row.get("gap") or row.get("restarted") or row.get("notice") == "source_gone":
                counts["gaps_or_restarts"] += 1
            if b is None and "payload_b64" in row:
                b = json.loads(base64.b64decode(row["payload_b64"]))
            if not isinstance(b, dict):
                continue
            at = h.get("at_us", row.get("at_us"))
            rows.append((t, b, at, row.get("at")))
    # Same alignment as tools/brain-v3-acceptance/chain.py:lamp_run. Mac
    # reception is approximate. Never use it for physical overlap counts.
    offset = sorted(offsets)[len(offsets) // 20] if offsets else None
    for t, b, at, received in rows:
        stamped = at is not None
        if at is None and offset is not None and received is not None:
            at = received * 1000 - offset
            counts["aligned_rows"] += 1
        yield t, b, at, stamped


def count(path):
    c = Counter()
    state = state_at = last = None
    played, windows, words, ends = [], [], set(), {}
    for t, b, at, stamped in read(path, c):
        c[t] += 1
        if t == "voice/state":
            if state == "speaking" and b["state"] != state:
                last = max(last or 0, at or 0)
            state, state_at = b["state"], at
        elif t == "voice/playout":
            last = max(last or 0, at or 0)
        elif t == "voice/line":
            ask = b.get("ask")
            if ask and (b.get("text") or "").strip():
                words.add(ask)
                if ask in ends:
                    last = max(last or 0, ends[ask])
            if b.get("own") != "care" and b.get("source") == "reply":
                last = max(last or 0, at or 0)
        elif t == "speaker/played" and b["to"] > b["from"]:
            played.append((b["start_us"], b["end_us"]))
            if ask := b.get("of"):
                ends[ask] = max(ends.get(ask, 0), at or 0)
                if ask in words:
                    last = max(last or 0, ends[ask])
        elif t == "ears/classes" and b.get("status") == "scored":
            c[b["own_voice"]] += 1
            if b["own_voice"] != "unknown":
                continue
            w, scores = b["window"], b["scores"]
            start, end, done = w["start_us"], w["end_us"], w["completed_us"]
            if not start < end <= done <= end + MAX_AGE:
                c["bad_window"] += 1
                continue
            # World::lamp_quiet_through, in recorder order. Keep missing or
            # unaligned clocks separate instead of counting them as quiet.
            gate = "unmeasured"
            if at is not None and done <= at <= end + MAX_AGE and state_at is not None:
                if at - state_at > FRESH:
                    gate = "stale"
                elif state == "speaking":
                    gate = "speaking"
                elif last is not None and last >= at - (end - start) - TAIL:
                    gate = "recent"
                else:
                    gate = "quiet"
            published = at if stamped and done <= at <= end + MAX_AGE else None
            if published is not None:
                c["publication_known"] += 1
            windows.append((start, end, done, published, gate, scores["laughter"], scores["music"]))

    # Speaker intervals can be reported after the classification. Include
    # the same tail as world. Prefix maxima cover overlapping sample ranges.
    starts, through = [], []
    for start, end in sorted(played):
        starts.append(start)
        through.append(max(through[-1] if through else 0, end + TAIL))

    def overlaps(start, end):
        i = bisect.bisect_left(starts, end)
        return i > 0 and through[i - 1] >= start

    for start, end, done, published, gate, laughter, music in windows:
        actual = overlaps(start, end)
        # The end of classification is a lower bound on publication. This
        # comparison uses only lamp timestamps, even in a Mac recording.
        shifted = overlaps(start + done - end, done)
        kinds = ["all"]
        if laughter > .05:
            kinds.append("laugh")
        if music > .6:
            kinds.append("music")
        for name in kinds:
            c[f"{name}.windows"] += 1
            if not starts:
                c[f"{name}.no_playback_data"] += 1
                continue
            c[f"{name}.{gate}.{'overlap' if actual else 'clear'}"] += 1
            if published is not None and overlaps(start + published - end, published) != actual:
                change = "only_at_publication" if not actual else "lost_at_publication"
                c[f"{name}.{change}.{gate}"] += 1
            if shifted != actual:
                change = "only_at_completion" if shifted else "only_at_capture"
                c[f"{name}.{change}.{gate}"] += 1
    return c


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    total = Counter()
    for run in parser.parse_args().runs:
        path = run.expanduser()
        if not path.exists():
            path = Path.home() / "lamp-camera" / path
        counts = count(path / "bus.jsonl" if path.is_dir() else path)
        print(run.name, json.dumps(counts, sort_keys=True))
        total.update(counts)
    print("ALL", json.dumps(total, sort_keys=True))
