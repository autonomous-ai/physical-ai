"""Why a return in an-hour needs a look. Run beside hour.py, never in its place.

    python3 -IB pairs.py FOLDER [--read marks.json]

Use the same marks as hour.py (case id to true or false). No words leave the
recording. A heard line shows the ear had words, not that it got them right.
A wrong answer alone cannot say whether the talk was ever told the fact.
For the four comparisons marked 'own' read both turns together. Check the
first reply for a cut, missing words or an earlier error before judging a return.
The last pair depends on the original context even if there was no first reply. Never infer a memory failure from missing evidence.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hour


def evidence(row):
    if row["says"] == "not played":
        return "not played"
    if not row["heard"]:
        return "unheard"
    if not row["taken"]:
        return "not taken"
    if not row["answer"]:
        return "no reply"
    if hour.CUT in row["answer"]:
        return "check cut"
    if row["case"].get("holds") and row["says"].startswith("wrong:"):
        return "check wording"
    return "reply"


def diagnose(later, marks):
    """Keep exclusions and the original reader's grading separate from the two observed turns."""
    case, result = later["case"], later["says"]
    if result in ("not played", "not heard", "rung into", "no pair", "too early"):
        return result
    if not later["taken"]:
        return "return not taken"
    if not later["answer"]:
        return "return without words"
    if result == "to read":
        if case["id"] not in marks:
            return "needs reader"
        return "reader yes" if marks[case["id"]] else "reader no"
    return "expected words" if result == "right" else "check answer"


def report(folder, marks):
    rows = {r["case"]["id"]: r for r in hour.read(folder)}
    times = {r["id"]: r["said"][0]["from"] for r in hour.rows(folder, "cases.jsonl") if r.get("said")}
    totals = Counter()
    print("first | return | gap (s) | first turn | return turn | check")
    for key, later in rows.items():
        first = later["case"].get("back")
        if not first:
            continue
        gap = (times[key] - times[first]) // 1000 if first in times and key in times else "-"
        result = diagnose(later, marks)
        totals[result] += 1
        print(first, key, gap, evidence(rows[first]), evidence(later), result, sep=" | ")
    for result, count in sorted(totals.items()):
        print(result, count)
    return totals


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--read", type=Path)
    args = parser.parse_args()
    marks = json.loads(args.read.read_text()) if args.read else {}
    if not isinstance(marks, dict) or any(type(v) is not bool for v in marks.values()):
        parser.error("give a JSON object of case ids to true or false")
    report(args.folder, marks)
