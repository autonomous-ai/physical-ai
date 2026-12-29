#!/usr/bin/env python3
"""Check the three published readings of a frozen day (#13122, 8174363160).

After checking all three seals and the holder's key against the same snapshot,
prepare one JSON object per file. Use only the build SHA, ISO local day, count
of openings on Mirror's a, key from blind_day.py --key and normalized grades.
For example, with one case:

{"build": "<full commit>", "day": "2026-12-30", "openings": 1,
 "key": "01  a+c  heard",
 "rooms16": "01 Y", "reviewer5": "01 U", "arena": "01 Y"}

Each string is a table with one numbered line per opening. Y means worth it,
N better quiet, U unknown. No wording, seals or recordings needed here. Run
python3 -IB blind_results.py DAY1.json [DAY2.json ...] on complete days only.
"""
from argparse import ArgumentParser
from collections import Counter
from datetime import date
import json
from pathlib import Path
import re


def table(text, choices, size):
    result = {}
    for line in text.splitlines():
        number, *fields = line.split()
        if not number.isascii() or not number.isdecimal():
            raise ValueError("bad case number")
        index = int(number)
        if index in result or not 1 <= index <= size or tuple(fields) not in choices:
            raise ValueError("invalid or repeated case")
        result[index] = tuple(fields)
    if len(result) != size:
        raise ValueError("incomplete table")
    return result


def vote(first, second, third):
    if first == second:
        return first
    return third if third in (first, second) else "split"


def count(days):
    seen = set()
    builds = set()
    totals = {"a": Counter(), "c": Counter()}
    for day in days:
        stamp = date.fromisoformat(day["day"])
        size = day["openings"]
        if stamp in seen or type(size) is not int or size < 0:
            raise ValueError("duplicate day or invalid size")
        seen.add(stamp)
        if not re.fullmatch("[a-f0-9]{40}", day["build"]):
            raise ValueError("expected a full build SHA")
        builds.add(day["build"])
        if len(builds) != 1:
            raise ValueError("different builds")
        key = table(day["key"], {(g, v) for g in ("a", "a+c")
                                for v in ("heard", "unheard")}, size)
        readers = [table(day[name], {("Y",), ("N",), ("U",)}, size)
                   for name in ("rooms16", "reviewer5", "arena")]
        for number, (groups, outcome) in key.items():
            verdict = vote(*(r[number][0] for r in readers))
            for group in groups.split("+"):
                totals[group][verdict] += 1
                if verdict == "Y" and outcome == "heard":
                    totals[group]["heard"] += 1
    return totals


def report(tally):
    n, m = tally["Y"], tally["heard"]
    status = "too few to judge" if n < 20 else ("held" if 10 * m >= 9 * n else "missed")
    return (f"worth it {n}, heard {m}, {status} | better quiet {tally['N']}, "
            f"unknown {tally['U']}, no majority {tally['split']}")


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate field")
    return fields


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("days", type=Path, nargs="+")
    args = parser.parse_args()
    try:
        totals = count(json.loads(path.read_text(), object_pairs_hook=unique_fields) for path in args.days)
    except (OSError, AttributeError, TypeError, KeyError, ValueError):
        raise SystemExit("Check the build, days, openings, key and all three tables. No result.")
    for group, tally in totals.items():
        print(group, report(tally))


if __name__ == "__main__":
    main()
