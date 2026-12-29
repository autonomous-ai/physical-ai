#!/usr/bin/env python3
"""Check the three published readings of a frozen day (#13122, 8174363160).

python3 -IB blind_results.py --seals SEALS.json DAY1.json [DAY2.json ...]

Use a separate list of the published seals for exactly the days being counted.
Take the expected SHA-256 for each reader from their commitment on the issue,
and the key digest from the holder's independently identified frozen output
after all three readers have sealed. Never derive this list from the files
being checked. This verifies the join, not who posted each commitment.

Use one stable, unique reference per frozen print, such as the commit and
path of its first publication. Two different days may have equal grades.

Each DAY file is one object. For example, with one opening:
{"build": "<full commit>", "day": "2026-12-30", "sample": "<frozen print ref>",
 "openings": 1, "key": "01  a+c  heard",
 "rooms16": "01 Y -", "reviewer5": "01 U -", "arena": "01 N unseen"}

SEALS is a JSON array of those same objects with the four tables replaced by
their expected lowercase digests. Before opening ballots, copy each
frozen public table into "context" in its seal record, as one string with
newlines. Never use the holder's copy. Bare lists of zero-face numbers
cannot establish that nobody was in view.

Keep each original UTF-8 table intact, including its last newline. Optional
first line: @ DAY BUILD SAMPLE ROLE (space-separated, role as above). Optional
last line: salt TOKEN. Seal the reason with the vote (#13122, 8179509392).
Each reader writes one numbered line per opening:
01 Y -       worth saying
02 U -       uncertain
03 N -       better quiet for another reason
04 N unseen  better quiet because nobody was in view

Use unseen only if that fact decided your vote, the row says "in view 0"
and body is faint or none (#13122, 8181660827). Someone can listen off camera.
The key from blind_day.py is unchanged. No words or recordings needed.

The spoken row (#13122, 8175564905) asks the reverse question. Of all heard
matters in this mixed set, at most one in ten should have been kept quiet
by majority vote. Count a+c once. Show uncertainty and splits separately.
"""
from argparse import ArgumentParser
from collections import Counter
from datetime import date
from hashlib import sha256
import json
from pathlib import Path
import re


READERS = ("rooms16", "reviewer5", "arena")


def verified(days, seals):
    """Verify raw inputs before parsing a single vote."""
    expected = {}
    samples = set()
    for record in seals:
        stamp = record["day"]
        if stamp in expected:
            raise ValueError("duplicate seal day")
        sample = record["sample"].strip()
        if not sample or sample in samples:
            raise ValueError("missing or repeated frozen sample")
        samples.add(sample)
        expected[stamp] = record
    checked = []
    for raw in days:
        day = dict(raw)
        record = expected.pop(day["day"])
        if any(day[k] != record[k] for k in ("build", "sample", "openings")):
            raise ValueError("different frozen sample")
        for role in (*READERS, "key"):
            text = day[role]
            if sha256(text.encode("utf-8")).hexdigest() != record[role]:
                raise ValueError("wrong seal for this day and role")
            lines = text.splitlines()
            if lines and lines[0].startswith("@ "):
                header = f"@ {day['day']} {day['build']} {day['sample']} {role}"
                if lines.pop(0) != header:
                    raise ValueError("different sealed header")
            if lines and re.fullmatch(r"salt \S+", lines[-1]):
                lines.pop()
            day[role] = "\n".join(lines)
        # Visibility comes from the independent print, never the ballots.
        day["context"] = record.get("context", "")
        checked.append(day)
    if expected or not checked:
        raise ValueError("missing days")
    return checked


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


def unseen_allowed(context, size):
    """Read zero faces and the body together from the frozen sampler output."""
    if context == "":
        return set()
    lines = context.splitlines()
    if lines and lines[0].startswith("# "):
        lines.pop(0)  # Count service heading.
    if len(lines) != size:
        raise ValueError("wrong context size")
    eligible = set()
    for number, line in enumerate(lines, 1):
        match = re.fullmatch(
            r"([0-9]+)  [0-9]+\.[0-9] s  in view ([0-9]+|unknown), "
            r"near (?:[0-9]+|unknown), facing (?:[0-9]+|unknown)  "
            r"body (somebody|faint|no points|none|unknown)  "
            r"arrived last minute (?:yes|no|unknown)  said before (?:yes|no|unknown)", line)
        if not match or int(match[1]) != number:
            raise ValueError("expected the numbered public context")
        if match[2] == "0" and match[3] in ("faint", "none"):
            eligible.add(number)
    return eligible


def count(days):
    seen = set()
    builds = set()
    totals = {"a": Counter(), "c": Counter(), "spoken": Counter(), "reason": Counter()}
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
        eligible = unseen_allowed(day.get("context", ""), size)
        choices = {("Y", "-"), ("N", "-"), ("U", "-"), ("N", "unseen")}
        readers = [table(day[name], choices, size) for name in READERS]
        for number, (groups, outcome) in key.items():
            votes, reasons = zip(*(r[number] for r in readers))
            unseen = reasons.count("unseen")
            if unseen and number not in eligible:
                raise ValueError("unseen requires zero faces and body faint or none")
            # Count the reason once per opening, even when also in c or heard.
            totals["reason"]["quiet"] += votes.count("N")
            totals["reason"]["unseen"] += unseen
            totals["reason"]["majority"] += int(unseen >= 2)
            verdict = vote(*votes)
            if outcome == "heard":
                totals["spoken"][verdict] += 1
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


def spoken_report(tally):
    heard, quiet = sum(tally.values()), tally["N"]
    status = "too few to judge" if heard < 20 else ("held" if 10 * quiet <= heard else "missed")
    return (f"heard {heard}, better quiet {quiet}, {status} | worth it {tally['Y']}, "
            f"unknown {tally['U']}, no majority {tally['split']}")


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate field")
    return fields


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--seals", required=True, type=Path)
    parser.add_argument("days", type=Path, nargs="+")
    args = parser.parse_args()
    try:
        seals = json.loads(args.seals.read_text(), object_pairs_hook=unique_fields)
        days = [json.loads(path.read_text(), object_pairs_hook=unique_fields) for path in args.days]
        totals = count(verified(days, seals))
    except (OSError, AttributeError, TypeError, KeyError, ValueError):
        raise SystemExit("Check the seals, samples, build, days, openings, visibility, key and three ballots. No result.")
    for group in ("a", "c"):
        print(group, report(totals[group]))
    print("spoken", spoken_report(totals["spoken"]))
    reason = totals["reason"]
    print(f"nobody in view decided {reason['unseen']} of {reason['quiet']} quiet votes"
          f" | at least two readers on {reason['majority']} of {totals['a']['N']} majority-quiet openings")


if __name__ == "__main__":
    main()
