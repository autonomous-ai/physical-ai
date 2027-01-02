#!/usr/bin/env python3
"""Test C (egolife.py): does it help the model that answers if each line it is shown also says how long ago that was? No memory runs; what a run found is used again.

    how_long_ago.py make RECORD FOUND OUT    FOUND a run's found.jsonl; OUT/as-it-is and OUT/with-ages, each with the same 150 questions
    egolife.py choose RECORD OUT/as-it-is OUT/with-ages       300 calls
    how_long_ago.py score RECORD OUT

The 150: every question with "when was/were/did" in it (75 of the 496 that count), and as many of the others, drawn by a fixed seed, to see what it costs them.
The ages are worked out from the line's own time and the question's, by a program; nothing else in the text differs."""
import json, os, random, re, sys
from datetime import datetime, timedelta
from egolife import ZONE, rows, twice, write

DAY = re.compile(r"^on \w+ (\d+ \w+ \d{4}) \(", re.M)
WHEN = re.compile(r"\bwhen (was|were|did)\b", re.I)
ARMS = ("as-it-is", "with-ages")


def ago(then, now):
    days, minutes = (now.date() - then.date()).days, max(0, round((now - then) / timedelta(minutes=1)))
    day = "today" if days == 0 else "yesterday" if days == 1 else "the day before yesterday" if days == 2 else f"{days} days ago"
    long = f"{minutes} minutes" if minutes < 60 else f"{round(minutes / 60)} hours" if minutes < 90 * 60 else ""
    return f"{day}, {long} ago" if long else day


def aged(found, at_ms):
    now, day, out = datetime.fromtimestamp(at_ms / 1000, ZONE), None, []
    for line in found.split("\n"):
        if head := DAY.match(line):
            day = datetime.strptime(head[1], "%d %B %Y").date()
        elif day and (clock := re.match(r"  - (\d\d):(\d\d) ", line)):
            then = datetime(day.year, day.month, day.day, int(clock[1]), int(clock[2]), tzinfo=ZONE)
            line = f"  - {clock[1]}:{clock[2]} ({ago(then, now)}) {line[clock.end():]}"
        out.append(line)
    return "\n".join(out)


def picked(record):
    counts = {row["id"] for row in rows(record, "choices.jsonl") if not twice(row)}
    asked = {row["id"]: row["text"] for row in rows(record, "questions.jsonl") if row["id"] in counts}
    when = sorted(name for name, text in asked.items() if WHEN.search(text))
    return when, sorted(random.Random(13470).sample(sorted(set(asked) - set(when)), len(when)))


def make(record, found, out):
    when, others = picked(record)
    of = {row["id"]: row for row in rows(found)}
    for arm in ARMS:
        os.makedirs(os.path.join(out, arm))
        write(os.path.join(out, arm, "found.jsonl"), [of[name] if arm == "as-it-is" else {**of[name], "found": aged(of[name]["found"], of[name]["at_ms"])} for name in when + others])
    print("when", len(when), "others", len(others), "letters as it is", sum(len(of[name]["found"]) for name in when + others),
          "with ages", sum(len(row["found"]) for row in rows(out, "with-ages", "found.jsonl")))


def score(record, out):
    right = {row["id"]: row["right"] for row in rows(record, "choices.jsonl")}
    chosen = {arm: {row["id"]: row["chosen"] for row in rows(out, arm, "chosen.jsonl")} for arm in ARMS}
    print("| | of | as it is | with ages | only as it is | only with ages |\n|---|---:|---:|---:|---:|---:|")
    for name, part in zip(("when was it", "the others"), picked(record)):
        one, two = ({q for q in part if chosen[arm][q] == right[q]} for arm in ARMS)
        print(f"| {name} | {len(part)} | {len(one)} | {len(two)} | {len(one - two)} | {len(two - one)} |")


if __name__ == "__main__":
    if sys.argv[1:2] not in (["make"], ["score"]):
        sys.exit(__doc__)
    os.umask(0o077)
    globals()[sys.argv[1]](*sys.argv[2:])
