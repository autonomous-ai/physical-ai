#!/usr/bin/env python3
"""failed_when.py HH:MM:SS RUN... : lines whose reader failed (`words_unknown`), before and after a moment of the day at which the connection went.

RUN: as unread.py takes it, with `hearing/line`. The clock is Vietnam's. A line counts at its last `hearing/line` that was over. Times and counts, no word."""
import collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from faced_what import rows
from unread import kind, person

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def main(moment, runs):
    went, last = datetime.time.fromisoformat(moment), {}
    for at, topic, body in rows(runs):
        if topic == "hearing/line" and body.get("final") and body.get("line"):
            last[body["line"]] = (at, {**body, "words": body.get("words"), "again": body.get("again")})
    if not last:
        sys.exit("no line that was over in there")
    table, minutes = collections.Counter(), collections.Counter()
    for at, line in last.values():
        clock = datetime.datetime.fromtimestamp(at / 1000, ZONE)
        half, failed = "after" if clock.time() >= went else "before", kind(line) == "the reader failed"
        table[half, "lines"] += 1
        if failed:
            table[half, person(line)] += 1
            minutes[f"{clock:%d %b %H:%M}"] += 1
    print(f"| {moment} | lines over | the reader failed: a person | a noise | not said |\n|---|---:|---:|---:|---:|")
    for half in ("before", "after"):
        print(f"| {half} | " + " | ".join(str(table[half, what]) for what in ("lines", "a person", "a noise", "not said")) + " |")
    print("\nby the minute: " + (", ".join(f"{minute} {count}" for minute, count in sorted(minutes.items())) or "none"))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:]) if len(sys.argv) > 2 else sys.exit(__doc__)
