#!/usr/bin/env python3
"""What of each day is left in what Mastra hands over? Counts alone, no word of the record or of the notes.

    python3 -B mastra_days.py RECORD OUT        RECORD has lines.jsonl, OUT the run's found.jsonl; the last question's find is counted

For each day of the record: its lines and letters, the notes that stand under that day and their letters, and how many of its lines still stand
there word for word. A day with lines and no notes and none word for word is gone. Notes under a heading that names no day are counted apart."""
import collections, json, os, re, sys
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
HEADING = re.compile(r"^\W*Date:\W*(.*)$")
RAW = re.compile(r"^\[(\d{4}-\d\d-\d\d) \d\d:\d\d\] ")


def day_of(text):
    """The day a heading names, whichever way it is written; None if it names none."""
    if found := re.search(r"\d{4}-\d\d-\d\d", text):
        return found[0]
    if found := re.search(r"([A-Za-z]{3})[a-z]*\.? (\d{1,2})(?:st|nd|rd|th)?,? (\d{4})", text):
        try:
            return datetime.strptime(" ".join(found.groups()), "%b %d %Y").date().isoformat()
        except ValueError:
            return None
    return None


def main(record, out):
    lines, letters = collections.Counter(), collections.Counter()
    for row in open(os.path.join(record, "lines.jsonl"), encoding="utf-8"):
        line = json.loads(row)
        day = datetime.fromtimestamp(line["at_ms"] / 1000, ZONE).date().isoformat()
        lines[day] += 1
        letters[day] += len(line["text"])
    with open(os.path.join(out, "found.jsonl"), encoding="utf-8") as rows:
        found = [json.loads(row)["found"] for row in rows][-1]
    notes, noted, raw, day, inside = collections.Counter(), collections.Counter(), collections.Counter(), "no day", False
    for text in found.splitlines():
        if "<observations>" in text or "</observations>" in text:
            inside, day = "</observations>" not in text, "no day"
        elif line := RAW.match(text):
            inside = False
            raw[line[1]] += 1
        elif inside and (heading := HEADING.match(text)):
            day = day_of(heading[1]) or "no day"
        elif inside and text.strip():
            notes[day] += 1
            noted[day] += len(text)
    print(f"{'day':10} {'lines':>7} {'letters':>9} {'notes':>6} {'letters':>8} {'word for word':>14}")
    for day in sorted(set(lines) | set(notes) | set(raw)):
        print(f"{day:10} {lines[day]:7} {letters[day]:9} {notes[day]:6} {noted[day]:8} {raw[day]:14}")
    gone = [day for day in lines if not notes[day] and not raw[day]]
    print(f"days {len(lines)}, gone {len(gone)}; letters handed over {len(found)}, of them notes {sum(noted.values())}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
