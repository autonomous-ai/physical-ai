#!/usr/bin/env python3
"""The count of many plays: count-plays.py FOLDER [--row "ROW'S NAME"] [--build HEAD]

FOLDER holds the plays' folders (each with its check.log), as run-scene.py leaves them. A made scene (made-scene.py) counts by its `CASE`
lines, any other scene by its verdict. A play with neither is told as one with no result, and is never counted as right. Last comes the
one line the PM puts on the page."""

import argparse
import collections
import os
import re
import sys


def read(folder):
    """Each play's (scene, right, all, what was bad), and how many had no result."""
    plays, none = [], 0
    for where, _, files in sorted(os.walk(folder, followlinks=True)):
        if "check.log" not in files:
            continue
        with open(os.path.join(where, "check.log"), errors="replace") as handle:
            lines = handle.read().splitlines()
        verdict = re.fullmatch(r"(PASS|FAIL) ([a-z0-9-]+)", lines[-1]) if lines else None
        if not verdict:
            none += 1
            continue
        cases = [line for line in lines if line.startswith("CASE ")]
        if cases:
            bad = [line[9:] for line in cases if line.startswith("CASE bad")]
            # A made scene can fail beside its cases, on what every scene is checked for: told apart, for it isn't one of them.
            beside = [line for line in lines if line.startswith("FAIL ") and ":" in line and not line.startswith("FAIL case-")]
            plays.append((verdict[2], len(cases) - len(bad), len(cases), bad, beside))
        else:
            bad = [line[5:] for line in lines if line.startswith("FAIL ") and ":" in line]
            plays.append((verdict[2], int(verdict[1] == "PASS"), 1, bad, []))
    return plays, none


def update_count(folder, plan):
    """A missing scene or one in two machines' results cannot quietly change the denominator."""
    import json
    first = plan["first_seed"]
    expected = set(range(first, first + plan["total"]))
    seen = set()
    counts = collections.Counter()
    scripts = set()
    for where, _, files in os.walk(folder):
        if "cases.json" not in files:
            continue
        with open(os.path.join(where, "cases.json")) as f:
            case = json.load(f)
        seed = int(case["seed"])
        kind = case["cases"][0]["case"]
        if seed in seen or case["kind"] != "update":
            raise ValueError(f"repeated or wrong scene at {where}")
        seen.add(seed)
        scenes = []
        for name in ("before", "updated", "made"):
            with open(os.path.join(where, name + ".scene")) as f:
                scenes.append(f.read())
            stage = where if name == "made" else os.path.join(where, name)
            if not os.path.getsize(os.path.join(stage, "rec.jsonl")):
                raise ValueError(f"empty recording at {stage}")
        scripts.add(tuple(scenes))
        with open(os.path.join(where, "check.log")) as f:
            lines = f.read().splitlines()
        cases = [line for line in lines if line.startswith("CASE ")]
        if len(cases) != 1 or lines[-1] not in ("PASS made-update", "FAIL made-update"):
            raise ValueError(f"no verdict for {seed} in {where}")
        ok = cases[0].startswith("CASE ok ")
        if ok != (lines[-1] == "PASS made-update"):
            raise ValueError(f"contradictory verdict for {seed}")
        counts[kind, ok] += 1
        if not ok:
            print(f"{seed} ({where}): {cases[0]}")
    if seen != expected or len(scripts) != len(expected):
        raise ValueError(f"expected {len(expected)} distinct scenes, got {len(scripts)}. Other or missing seeds: {seen ^ expected}")
    for kind in sorted({key[0] for key in counts}):
        print(f"{kind}: {counts[kind, True]} of {counts[kind, True] + counts[kind, False]}")
    print(f"{len(seen)} distinct scenes, {len(seen)*3} recordings, {plan['previous'][:10]} to {plan['build'][:10]} and back")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder")
    parser.add_argument("--row", help="the row's name on the page")
    parser.add_argument("--build", default="?", help="the head the programs were built from")
    parser.add_argument("--update-plan", help="check every seed and all three recordings against this plan")
    args = parser.parse_args(argv)
    if args.update_plan:
        import json
        with open(args.update_plan) as f:
            update_count(args.folder, json.load(f))
    plays, none = read(args.folder)
    for scene in sorted({play[0] for play in plays}):
        its = [play for play in plays if play[0] == scene]
        right, everything = sum(play[1] for play in its), sum(play[2] for play in its)
        print(f"{scene}: {right} of {everything} right, in {len(its)} play(s)")
        for what, times in collections.Counter(re.sub(r"\d+(\.\d+)?", "N", bad.split(": ", 1)[-1]) for play in its for bad in play[3]).most_common():
            print(f"  bad, {times}: {what}")
        for what, times in collections.Counter(line.split(":")[0][5:] for play in its for line in play[4]).most_common():
            print(f"  beside the cases, failed in {times} play(s): {what}")
        print(f"ROW | {args.row or scene} | {right} of {everything} | virtual {everything}, lamp 0 | build {args.build[:10]}")
    if none:
        print(f"no result: {none} play(s), not counted")
    return 0 if plays else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
