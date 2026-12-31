#!/usr/bin/env python3
"""Whose words they are: how many asks fall away if "nobody called" is kept for the same words and voices, and was one of them a call?

    nobody_kept.py --test
    nobody_kept.py HEARING_LINE.jsonl.gz PAI_MIND_JOURNAL [--day 2026-12-31 --from 13:30 --to 14:30]

The journal alone tells "nobody's who called" from "they may go on"; `call/pause` has the same for both. Its answers of a line are matched
with that line's asks by their order. A line where the two differ in number is left aside, also one that only the record or only the journal
has, and its asks and answers are told: with any of those the count hasn't seen all. No model, no word is printed.
"""
import argparse, collections, datetime, json, re, sys

from left_out import rows

NOBODY = "nobody's who called, by the model"
SAID = re.compile(r"pai-call: line (\S+), \d+ words in the line beside others: (.*)")


def answers(journal, span=None):
    said, nobody = collections.defaultdict(list), False
    for row in journal:
        at = re.match(r"(\d+\.\d+)", row)
        if span and not (at and span[0] <= float(at[1]) < span[1]):
            continue
        if NOBODY in row:
            nobody = True
        elif found := SAID.search(row):
            what = "nobody" if nobody else "lost" if "no answer" in found[2] else "whole" if "are theirs" in found[2] else "may go on"
            said[found[1]].append(what)
            nobody = False
    return said


def count(lines, said):
    asks = collections.defaultdict(list)
    for ask in lines:
        if ask.get("since_name") and not ask.get("final"):
            asks[ask["line"]].append((ask.get("words"), json.dumps(ask.get("name_in_line"), sort_keys=True)))
    told, new = collections.Counter({"asks": 0, "left out": 0, "new": 0}), []
    for line in sorted({*asks, *said}):
        its = said.get(line, [])
        if len(asks[line]) != len(its):
            told["lines left aside"] += 1
            told["asks in them"] += len(asks[line])
            told["answers in them"] += len(its)
            continue
        kept = False
        for n, what in enumerate(its):
            told["asks"] += 1
            if kept and asks[line][n] == asks[line][n - 1]:
                told["left out"] += 1
                if what == "whole":
                    told["new"] += 1
                    new.append((line.split("-")[-1], n + 1))
            else:
                kept = what == "nobody"
    return told, new


def test():
    def row(what):
        head = "1.0 lamp pai-mind[1]: "
        nobody = [f"{head}pai-call: whose words they are: {NOBODY}"] if what == "nobody" else []
        text = {"nobody": "they may go on", "whole": "2 are theirs", "may go on": "they may go on", "lost": "no answer (cut)"}[what]
        return [*nobody, f"{head}pai-call: line x-1, 3 words in the line beside others: {text} (asked, 5 ms)"]

    said = ["nobody", "nobody", "whole", "nobody", "may go on", "whole", "lost", "nobody"]
    words = ["a", "a", "a", "b", "c", "c", "c", "c"]
    lines = [{"line": "x-1", "since_name": True, "words": word, "name_in_line": {"word": 0}} for word in words]
    told, new = count(lines, answers([line for what in said for line in row(what)]))
    assert (told["asks"], told["left out"], told["new"], new) == (8, 2, 1, [("1", 3)]), (told, new)
    told, _ = count(lines[1:], answers(row("nobody")))
    assert (told["lines left aside"], told["asks in them"], told["answers in them"]) == (1, 7, 1)
    # A line that the journal doesn't have, and one that the record doesn't.
    for left in (count(lines, {}), count([], answers(row("nobody")))):
        assert left[0]["lines left aside"] == 1, left
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    args = argparse.ArgumentParser()
    args.add_argument("lines"), args.add_argument("journal")
    args.add_argument("--day"), args.add_argument("--from", dest="since"), args.add_argument("--to")
    args = args.parse_args()
    span = args.day and [datetime.datetime.fromisoformat(f"{args.day}T{t}:00+07:00").timestamp() for t in (args.since, args.to)]
    with open(args.journal, errors="replace") as journal:
        told, new = count(rows(args.lines, span), answers(journal, span))
    print(", ".join(f"{name} {n}" for name, n in told.items()))
    if told["lines left aside"]:
        print("NOT WHOLE: no verdict from the 0 alone")
    for line, n in new:
        print(f"  NEW: line {line}, ask {n}")


if __name__ == "__main__":
    main()
