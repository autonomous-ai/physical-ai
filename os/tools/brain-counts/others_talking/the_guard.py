#!/usr/bin/env python3
"""What the lamp wished to bring up once more: what became of it, and did a remark ever leave without that check?

    the_guard.py JOURNAL...     journals of the lamp, "<seconds> <lamp> pai-mind[..]: ..." a line, plain or .gz; no model

Prints counts and clocks, no words. `asked_before.rs` checks each wish beside its wording. Kai's journal of 28 Dec showed three remarks decided while the question "was
that line about this thing?" was still open, and no word of why; the lamp of the office showed none of that kind in 573."""
import collections
import gzip
import re
import sys
import time

STEPS = (
    ("may be hurt", "somebody may be hurt, so the warning"),
    ("a danger", "and it is a danger: true"),
    ("a small worry", "and it is a danger: false"),
    ("in need", "beside somebody in need its own words"),
    ("found", "it wishes to bring up what it said"),
    ("about none", "is about none of the"),
    ("words: left unsaid", "its words are left unsaid"),
    ("words: said, changed", "ago: its words are said"),
    ("words: about something else", "its words are about something else, and said"),
    ("the same words", "it said just these words"),
    ("no answer in time", "whether it brought this up before isn't known"),
)
SMALL = "a small one before its own words"


def lines(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as journal:
        for line in journal:
            at, _, rest = line.partition(" ")
            try:
                yield float(at), rest
            except ValueError:
                continue


def main(paths):
    if not paths:
        sys.exit(__doc__)
    every = sorted({line for path in paths for line in lines(path)})
    steps = collections.Counter()
    said, alone = 0, []
    for at, (t, line) in enumerate(every):
        for step, mark in STEPS:
            if mark in line:
                steps[step] += 1
        if not re.search(r"decision \S+ for \S+: said true", line):
            continue
        said += 1
        after = [other for when, other in every[at : at + 60] if when - t < 0.4]
        before = [other for when, other in every[max(0, at - 200) : at] if t - when < 1.5]
        given_up = any("given up" in other and SMALL in other for other in after + before[-6:])
        why = any(mark in other for _, mark in STEPS for other in before + after[:4])
        if given_up and not why:
            alone.append(time.strftime("%H:%M:%S", time.localtime(t)))
    if not every:
        sys.exit("no line of a journal in there")
    clock = [time.strftime("%H:%M", time.localtime(t)) for t in (every[0][0], every[-1][0])]
    print(f"{clock[0]} to {clock[1]}: {len(every)} lines, {said} times it decided to say something\n")
    print("| what the check said | times |\n|---|---:|")
    for step, _ in STEPS:
        print(f"| {step} | {steps[step]} |")
    print(f"\nleft while the check was open, and nothing says why: {len(alone)}", *alone)


if __name__ == "__main__":
    main(sys.argv[1:])
