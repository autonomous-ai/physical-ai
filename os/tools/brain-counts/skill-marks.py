#!/usr/bin/env python3
"""Count a reader's verdicts on one skill. See skills/README.md for the four marks."""

import argparse
import json
from pathlib import Path

ROUND = {"comes": 10, "stays_out": 10, "does_it": 10, "yours": 5}


def count(lines):
    """Each trial has a unique name within its mark. Leave unplayed trials visible."""
    marks = {name: {} for name in ROUND}
    for number, line in enumerate(lines, 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        fields = line.split(maxsplit=3)
        if len(fields) < 3 or fields[0] not in marks or fields[2] not in ("yes", "no", "?"):
            raise ValueError(f"line {number}: expected MARK CASE yes|no|? [evidence]")
        mark, case, verdict = fields[:3]
        if case in marks[mark]:
            raise ValueError(f"line {number}: repeated {mark} case {case}")
        marks[mark][case] = verdict

    scores, pending = {}, {}
    for name, trials in marks.items():
        votes = list(trials.values())
        played = len(votes) - votes.count("?")
        scores[name] = [votes.count("yes"), played] if played else None
        left = max(ROUND[name], len(votes)) - played
        if left:
            pending[name] = left
    return scores, pending


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("skill", help="skill folder name")
    parser.add_argument("sheet", type=Path, nargs="?", help="omit to print a blank round")
    args = parser.parse_args()
    if args.sheet is None:
        print(f"# {args.skill}")
        for name, size in ROUND.items():
            for n in range(1, size + 1):
                print(f"{name} {n:02} ?")
        return
    try:
        lines = args.sheet.read_text(encoding="utf-8").splitlines()
        if not lines or lines[0].strip() != f"# {args.skill}":
            parser.error(f"the sheet must start with # {args.skill}")
        scores, pending = count(lines)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps({"skill": args.skill, **scores, "pending": pending}))


if __name__ == "__main__":
    main()
