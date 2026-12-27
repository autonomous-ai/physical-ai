"""Offline, counts only. Run note_steps.py RUN... [--start 2026-12-28T01:52 --minutes 8].
Use recorder time in the lamp's zone (set TZ on the reader). One row per minute.
The page has minute stamps but no IDs. Match occurrence counts, never infer a
particular step wrote a particular line. A later snapshot may cover a gap.
"""
import argparse
import collections
import datetime as dt
import gzip
import json
import pathlib
import re


# WorldEventKind::starts_a_step on 6f186af7bc. Count observed signals beside the
# steps, without inferring a cause when an ID is absent or an event was missed.
STARTS = {"arrived", "left", "face_came", "known", "facing", "touch", "called",
          "laughed", "faced_line", "hand_raised", "sudden_sound"}


def rows(paths, start, minutes):
    stats = [collections.Counter() for _ in range(minutes)]
    steps, seen, pages = {}, set(), collections.Counter()
    asked = collections.Counter()
    authors = collections.Counter()
    malformed = 0
    first = int(start.timestamp() * 1000)
    for path in paths:
        if path.is_dir():
            path = path / "bus.jsonl"
            if not path.exists():
                path = path.with_suffix(".jsonl.gz")
        reader = gzip.open if path.suffix == ".gz" else open
        with reader(path, "rb") as source:
            for raw in source:
                try:
                    event = json.loads(raw)
                    at, topic, body = int(event["at"]), event["t"], event["b"]
                except (ValueError, TypeError, KeyError, OverflowError):
                    malformed += 1
                    continue
                n = (at - first) // 60000
                if not isinstance(body, dict):
                    continue
                if topic == "memory/today" and body["day"] == start.date().isoformat():
                    # Repeated or overlapping snapshots are not new writes.
                    snapshot = collections.Counter()
                    for line in body.get("text", "").splitlines():
                        match = re.fullmatch(r"- (\d\d:\d\d) (.+)", line)
                        if match:
                            snapshot[match.groups()] += 1
                    pages |= snapshot
                if not 0 <= n < minutes:
                    continue
                stats[n]["bus"] += 1
                if topic == "thought/step" and body.get("id"):
                    steps.setdefault(body["id"], (at, body))
                if topic == "hearing/line" and body.get("final") and body.get("words"):
                    seen.add((n, "heard", body.get("line")))
                if topic == "world/events" and body.get("kind") in STARTS:
                    seen.add((n, body["kind"], body.get("at_us")))
    for n, kind, _ in seen:
        stats[n][kind] += 1
    last = None
    for at, step in sorted(steps.values(), key=lambda pair: pair[0]):
        n = (at - first) // 60000
        counts = stats[n]
        counts["steps"] += 1
        cause = step.get("cause")
        counts[cause if cause in ("change", "clock") else "unknown"] += 1
        if step.get("cause_id"):
            counts["named_cause"] += 1
        if step.get("withheld"):
            counts["withheld"] += 1
            last = None
            continue
        notes = [a["what"] for a in step.get("actions", []) if a["kind"] == "note"]
        counts["steps_with_note"] += bool(notes)
        counts["notes"] += len(notes)
        for text in set(notes):
            authors[n, text] += 1
        asked.update((n, text) for text in notes)
        if last and last[0] == n:
            prev = last[1]
            counts["pairs"] += 1
            for key in ("seeing", "thought", "notes", "listening"):
                value = step["answers"].get(key)
                if value and value == prev["answers"].get(key):
                    counts["same_" + key] += 1
            if step.get("seen_at_us") and step["seen_at_us"] != prev.get("seen_at_us"):
                counts["new_frame"] += 1
        last = n, step
    for n, counts in enumerate(stats):
        stamp = (start + dt.timedelta(minutes=n)).strftime("%H:%M")
        matching = []
        for (minute, text), total in pages.items():
            if minute == stamp:
                matching.append((total, authors[n, text]))
                counts["page_lines_seen"] += total
                counts["same_minute_matches"] += min(total, asked[n, text])
        counts["largest_page_repeat"], counts["steps_for_it"] = max(matching, default=(0, 0))
        counts["largest_step_repeat"] = max((v for (m, _), v in authors.items() if m == n), default=0)
        yield stamp, dict(counts)
    yield "input", {"malformed": malformed}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=pathlib.Path)
    parser.add_argument("--start", type=dt.datetime.fromisoformat, default="2026-12-28T01:52")
    parser.add_argument("--minutes", type=int, default=8)
    args = parser.parse_args()
    if (args.start.second or args.start.microsecond or args.start.tzinfo or
            not 0 < args.minutes <= 1440 - args.start.hour * 60 - args.start.minute):
        parser.error("use whole local minutes within one day")
    for label, counts in rows(args.runs, args.start, args.minutes):
        print(label, json.dumps(counts, sort_keys=True))
