#!/usr/bin/env python3
"""Compare two pai-call decisions on the same line, from saved pai-mind logs.

Use short-unix or short-iso-precise journal files (optionally gzip). No words
or IDs are printed. Each duration is the entire local decision, including
fallbacks. A late result alone cannot prove the lamp waited for it.
"""
import argparse
from collections import Counter, defaultdict
from datetime import datetime, timedelta, timezone
from decimal import Decimal
import gzip
from pathlib import Path
import re
from statistics import median

ICT = timezone(timedelta(hours=7))
# os/crates/mind/src/call/run.rs on bdf4432363. The journal identifies the
# line, but not the pause. Do not guess which of several answers to pair.
WHOM = re.compile(r"was said to: .*? \(asked, (\d+) ms\)")
FINISHED = re.compile(r", quiet for \d+ ms, finished: (\w+) \(asked, (\d+) ms\)")
ABORTED = re.compile(r": (?:(?:Whom|Finished).*is asked no longer|no answer \(|a stop or a mute ended the question|nobody could be asked whom|no answer at a pause)")


def millis(stamp):
    if re.fullmatch(r"\d+(?:\.\d+)?", stamp):
        return int(Decimal(stamp) * 1000)
    when = datetime.fromisoformat(stamp.replace("Z", "+00:00"))
    if when.tzinfo is None:
        raise ValueError("missing time zone")
    return int(when.timestamp()) * 1000 + when.microsecond // 1000


def parse(text):
    _, sep, rest = text.partition("pai-call: line ")
    if not sep:
        return
    matched = re.match(r"(\S+?)(?=, quiet for |: | )(.*)", rest)
    if not matched:
        return
    line, msg = matched.groups()
    msg = msg.lstrip()
    if match := WHOM.match(msg):
        return line, "whom", int(match[1]), ""
    if match := FINISHED.match(msg):
        return line, "finished", int(match[2]), match[1]
    if msg.startswith("settled: "):
        return line, "settled", 0, "called" if msg.startswith("settled: called by") else "other"
    if ABORTED.match(msg) or msg.startswith(": no new word, finished as before"):
        return line, "uncertain", 0, ""


def read(paths):
    # Overlapping exports can repeat the same record. Preserve multiplicity
    # within each file and never retain the surrounding journal text.
    events = Counter()
    for path in paths:
        part = Counter()
        opener = gzip.open if path.suffix == ".gz" else open
        with opener(path, "rt", errors="replace") as lines:
            for text in lines:
                item = parse(text)
                if item:
                    stamp = text.split(None, 1)[0]
                    try:
                        at = millis(stamp)
                    except ValueError:
                        raise SystemExit("Unrecognized journal time. Use short-unix or short-iso-precise.") from None
                    part[(at, *item)] += 1
        events |= part
    grouped = defaultdict(lambda: defaultdict(list))
    for at, line, kind, took, result in events.elements():
        grouped[line][kind].append((at, took, result))
    return grouped


def measure(grouped, start, end):
    counts, samples = Counter(), defaultdict(list)
    for events in grouped.values():
        whom, finish, settled = (events.get(k, []) for k in ("whom", "finished", "settled"))
        if not any(start <= at < end for at, _, _ in whom + finish):
            continue
        counts["lines"] += 1
        if not whom or not finish:
            counts["whom only" if whom else "finished only"] += 1
            continue
        if len(whom) != 1 or len(finish) != 1 or len(settled) > 1 or events.get("uncertain"):
            counts["repeated, cancelled or reused"] += 1
            continue
        (a, da, _), (b, db, result) = whom[0], finish[0]
        if min(a - da, b - db) < start or max(a, b) >= end:
            counts["crosses window"] += 1
            continue
        if result == "NotKnown":
            counts["finish unknown"] += 1
            continue
        overlap = min(a, b) - max(a - da, b - db)
        # Signed end gap: positive means the finished question returned last.
        sample = (b - a, overlap)
        samples["one each"].append(sample)
        if not settled:
            counts["no settlement"] += 1
        elif settled[0][0] < max(a, b):
            counts["settled before both returned"] += 1
        elif settled[0][2] != "called" or result != "Yes":
            counts["other settlement or unfinished"] += 1
        else:
            samples["called, finished Yes, both by settlement"].append(sample)
            if overlap > 0:
                samples["of those, overlapping"].append(sample)
    return counts, samples


def stats(rows):
    later = [gap for gap, _ in rows if gap > 0]
    first = [-gap for gap, _ in rows if gap < 0]
    return (len(rows), sum(overlap > 0 for _, overlap in rows),
            len(later), len(first), len(rows) - len(later) - len(first),
            median(later) if later else "-", median(first) if first else "-")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--from", dest="start", required=True, help="ICT YYYY-MM-DDTHH:MM, inclusive")
    parser.add_argument("--to", dest="end", required=True, help="ICT YYYY-MM-DDTHH:MM, exclusive")
    parser.add_argument("journal", nargs="+", type=Path)
    args = parser.parse_args()
    start, end = [int(datetime.strptime(t, "%Y-%m-%dT%H:%M").replace(tzinfo=ICT).timestamp()) * 1000
                  for t in (args.start, args.end)]
    if end <= start:
        parser.error("end must be after start")
    counts, samples = measure(read(args.journal), start, end)
    print("ICT", args.start, "to", args.end, "(exclusive). Journal times in ms.")
    print("Line coverage:", ", ".join(f"{key} {value}" for key, value in sorted(counts.items())))
    print("lines | pairs | overlap | finished last | whom last | tied | median gap if finished last | median gap if whom last")
    for label in ("one each", "called, finished Yes, both by settlement", "of those, overlapping"):
        print(label, *stats(samples[label]), sep=" | ")
    print("End gaps, not time to speech. Same-ms finishes tie. Durations are logged in whole ms.")
    if not samples["one each"]:
        print("No unambiguous pairs. No verdict.")


if __name__ == "__main__":
    main()
