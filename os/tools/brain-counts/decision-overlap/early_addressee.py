#!/usr/bin/env python3
"""Run per spoken list on saved pai-mind journal slices from 8aaa132eab.

Use short-unix or short-iso-precise. A positive gap means the partial
result came first. This measures neither accuracy nor speech latency.
"""
import argparse
import gzip
import re
import sys
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parent))
from decision_overlap import WHOM, millis

# To::for_others in for_me.rs. The boolean alone also includes Nobody and Own.
OTHERS = {"Person", "Phone", "Themselves", "Pet", "Radio"}
PARTIAL = re.compile(
    r", (\d+) words so far, seems for the lamp: (true|false) "
    r"\(asked, \d+ ms\)(?:, said to: (\w+))?"
)
LINE = re.compile(r"(\S+?)(?=, \d+ words so far, | was said to: )(.*)")


def measure(paths):
    early, ordinary = {}, {}
    missing_kind = set()
    for path in paths:
        opener = gzip.open if path.suffix == ".gz" else open
        with opener(path, "rt", errors="replace") as rows:
            for row in rows:
                head, sep, tail = row.partition("pai-call: line ")
                if not sep or not (event := LINE.fullmatch(tail.rstrip())):
                    continue
                line, message = event.groups()
                if WHOM.fullmatch(message.lstrip()):
                    clock = ordinary
                elif (part := PARTIAL.fullmatch(message)) and int(part[1]) >= 5:
                    if part[3] is None:
                        missing_kind.add(line)
                    if part[3] not in OTHERS or part[2] != "false":
                        continue
                    clock = early
                else:
                    continue
                try:
                    at = millis(head.split()[0])
                except (IndexError, ValueError):
                    raise SystemExit("Use short-unix or short-iso-precise timestamps.") from None
                # One first result per kind per line, even across overlapping exports.
                clock[line] = min(at, clock.get(line, at))
    if missing_kind:
        raise SystemExit(f"Missing addressee on {len(missing_kind)} lines. Check build and extracts.")
    gaps = [ordinary[line] - at for line, at in early.items() if line in ordinary]
    return len(early), len(early) - len(gaps), gaps


def report(total, missing, gaps):
    first = [gap for gap in gaps if gap > 0]
    later = [-gap for gap in gaps if gap < 0]
    print("First result for others at 5+ words | no ordinary result | paired")
    print(total, missing, len(gaps), sep=" | ")
    if not gaps:
        print("No paired lines. No timing verdict.")
        return
    print("Partial first | ordinary first | tied | median partial lead ms | median ordinary lead ms")
    print(len(first), len(later), gaps.count(0),
          median(first) if first else "-", median(later) if later else "-", sep=" | ")
    print("Journal completion times in whole ms. Same-ms results tie.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", nargs="+", type=Path)
    report(*measure(parser.parse_args().journal))
