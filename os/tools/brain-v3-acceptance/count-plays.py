#!/usr/bin/env python3
"""The count of many plays: count-plays.py FOLDER --planned PLAYS [--row "ROW'S NAME"] [--build HEAD]

FOLDER holds the plays' folders (each with its check.log), as run-scene.py leaves them. A made scene (made-scene.py) counts by its `CASE`
lines, any other scene by its verdict. PLAYS is how many were planned: a play that left no verdict, or nothing at all, is told as one
with no result, and is never counted as right. Last comes the one line the PM puts on the page."""

import argparse
import collections
import os
import re
import sys


def read(folder):
    """Each play's (scene, right, all, what was bad, what failed beside it), of those that came to a verdict."""
    plays = []
    for where, _, files in sorted(os.walk(folder, followlinks=True)):
        if "check.log" not in files:
            continue
        with open(os.path.join(where, "check.log"), errors="replace") as handle:
            lines = handle.read().splitlines()
        verdict = re.fullmatch(r"(PASS|FAIL) ([a-z0-9-]+)", lines[-1]) if lines else None
        if not verdict:
            continue
        cases = [line for line in lines if line.startswith("CASE ")]
        if cases:
            bad = [line[9:] for line in cases if line.startswith("CASE bad")]
            # A case that names its kind of use: `CASE ok KIND | which one: …`.
            kinds = [(line.startswith("CASE ok"), re.sub(r"^CASE \w+ ", "", line).split(" | ")[0]) for line in cases if " | " in line]
            # A made scene can fail beside its cases, on what every scene is checked for: told apart, for it isn't one of them.
            beside = [line for line in lines if line.startswith("FAIL ") and ":" in line and not line.startswith("FAIL case-")]
            plays.append((verdict[2], len(cases) - len(bad), len(cases), bad, beside, kinds))
        else:
            bad = [line[5:] for line in lines if line.startswith("FAIL ") and ":" in line]
            plays.append((verdict[2], int(verdict[1] == "PASS"), 1, bad, [], []))
    return plays


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder")
    parser.add_argument("--planned", type=int, required=True, help="how many plays there were to be")
    parser.add_argument("--row", help="the row's name on the page")
    parser.add_argument("--build", default="?", help="the head the programs were built from")
    args = parser.parse_args(argv)
    plays = read(args.folder)
    none = args.planned - len(plays)
    for scene in sorted({play[0] for play in plays}):
        its = [play for play in plays if play[0] == scene]
        right, everything = sum(play[1] for play in its), sum(play[2] for play in its)
        print(f"{scene}: {right} of {everything} right, in {len(its)} play(s)")
        for what, times in collections.Counter(re.sub(r"\d+(\.\d+)?", "N", bad.split(": ", 1)[-1]) for play in its for bad in play[3]).most_common():
            print(f"  bad, {times}: {what}")
        for what, times in collections.Counter(line.split(":")[0][5:] for play in its for line in play[4]).most_common():
            print(f"  beside the cases, failed in {times} play(s): {what}")
        kinds = collections.defaultdict(lambda: [0, 0])
        for good, kind in (case for play in its for case in play[5]):
            kinds[kind][0] += good
            kinds[kind][1] += 1
        for kind, (good, all_of_it) in sorted(kinds.items()):
            print(f"  kind: {kind}: {good} of {all_of_it}")
        print(f"ROW | {args.row or scene} | {right} of {everything} | virtual {everything}, lamp 0 | " +
              (f"kinds: {', '.join(sorted(kinds))} | " if kinds else "") + f"build {args.build[:10]}")
    if none < 0:
        print(f"MORE PLAYS THAN PLANNED: {len(plays)}, not {args.planned}: is an older one still in the folder?")
    if none > 0:
        print(f"NO RESULT: {none} of {args.planned} play(s), not in the count above")
    return 0 if plays else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
