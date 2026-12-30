#!/usr/bin/env python3
"""How often does an older picture from a little beside lie on the newest one, on a lamp? And then: does that work become the way, or go out again?

`pai-thought` writes one line for each such pair (`laying.rs`). It was let in to answer this and nothing else. **What is decided here was set on 31 December, before the first line was there:**

- **Out at once,** whatever the lamp says, if the count of the laid pairs (`laid_pairs.py`) ends with "neither holds": then a laid picture misleads the look.
- **Read once,** when there are 100 pairs out of 10 different hours. With fewer there is no verdict, only how many there are.
- **It becomes the way** if all three hold: laid in at least 50 of 100 pairs · of the laid, at least 9 in 10 differ in no more cells than before · at least 19 in 20 pairs took at most 500 ms.
- **Else it goes out.** So it does, too, if a week after the first lamp had it there are no 100 pairs: then it is too rare to be worth its lines (`--week-over`).

A pair with a picture that can't be read counts as not laid. Of light and dark, somebody and nobody, it prints the shares too; they decide nothing.
What it can't say: whether a laid picture lies *right*. Fewer cells that differ is a sign of it and no proof. A pair that was let go of before it was done has no line, nor has one where the body didn't say how it stood.

    journalctl -u pai-thought -o short-iso | laid_share.py [--week-over]

It prints numbers alone, no clock time and no word. How many pairs an hour has stays off public pages.
"""
import re
import sys

PAIRS, HOURS = 100, 10
LAID, NO_WORSE, IN_TIME, MOST_MS = 0.5, 0.9, 0.95, 500
# As the eyes have it (`dark::DARK_UNDER`).
DARK = 70
LINE = re.compile(
    r"an older picture beside the newest: taken (\d+) s before, moved ([\d.]+), light (\d+|-) and (\d+|-), "
    r"(?:both show [\d. -]+, cells (\d+|-) before and (\d+|-) laid|not laid, cells (\d+|-) before)"
    r", somebody in the older (yes|no), in the newest (yes|no), (\d+) ms"
)
HOUR = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d)")


def pairs(lines):
    for line in lines:
        if found := LINE.search(line):
            _, moved, was, now, before, after, _, older, newest, ms = found.groups()
            hour = HOUR.match(line)
            yield {
                "hour": hour and hour[1],
                "moved": float(moved),
                "dark": "-" not in (was, now) and min(int(was), int(now)) < DARK,
                "laid": before is not None,
                "no worse": before is not None and "-" not in (before, after) and int(after) <= int(before),
                "somebody": "yes" in (older, newest),
                "ms": int(ms),
            }


def share(these, what):
    return sum(map(what, these)) / len(these) if these else 0.0


def verdict(all_, week_over=False):
    hours = {one["hour"] for one in all_ if one["hour"]}
    if len(all_) < PAIRS or len(hours) < HOURS:
        few = f"{len(all_)} pairs out of {len(hours)} hours, {PAIRS} out of {HOURS} are needed"
        return f"OUT: too rare, {few}" if week_over else f"no verdict yet: {few}"
    laid = [one for one in all_ if one["laid"]]
    missed = [
        name
        for name, got, bar in (
            ("laid", share(all_, lambda one: one["laid"]), LAID),
            ("no worse once laid", share(laid, lambda one: one["no worse"]), NO_WORSE),
            ("in time", share(all_, lambda one: one["ms"] <= MOST_MS), IN_TIME),
        )
        if got < bar
    ]
    return "OUT: misses " + ", ".join(missed) if missed else "it becomes the way, if the laid pairs held"


def show(all_):
    def row(name, these):
        laid = [one for one in these if one["laid"]]
        print(f"{name}: {len(laid)} of {len(these)} laid, {sum(one['no worse'] for one in laid)} of {len(laid)} no worse once laid")

    row("all", all_)
    print(f"in time: {sum(one['ms'] <= MOST_MS for one in all_)} of {len(all_)}")
    row("somebody in one of them", [one for one in all_ if one["somebody"]])
    row("nobody in either", [one for one in all_ if not one["somebody"]])
    row("dark", [one for one in all_ if one["dark"]])
    row("moved by up to 10 of 100", [one for one in all_ if one["moved"] <= 0.1])
    row("moved by more", [one for one in all_ if one["moved"] > 0.1])


def test():
    # As `laying.rs`'s own test has them.
    laid = "an older picture beside the newest: taken 20 s before, moved 0.123, light 116 and 26, both show 0.00 0.10 0.90 1.00, cells 31 before and 2 laid, somebody in the older yes, in the newest no, 91 ms"
    not_laid = "an older picture beside the newest: taken 20 s before, moved 0.050, light 116 and 70, not laid, cells 31 before, somebody in the older no, in the newest no, 91 ms"

    def many(laid_n, n, hours=HOURS, one=laid):
        return list(pairs(f"2026-12-31T{at % hours:02}:00:00+0700 lamp pai-thought[1]: pai-thought: {one if at < laid_n else not_laid}" for at in range(n)))

    first, second = pairs([laid, "pai-thought: something else", not_laid])
    assert first["laid"] and first["no worse"] and first["dark"] and first["somebody"] and first["ms"] == 91 and first["moved"] == 0.123
    assert not second["laid"] and not second["dark"] and not second["somebody"]
    assert not next(pairs([not_laid.replace("116 and 70", "- and 70").replace("cells 31", "cells -")]))["laid"]
    assert verdict(many(50, 100)).startswith("it becomes the way") and verdict(many(49, 100)) == "OUT: misses laid"
    assert verdict(many(99, 99)).startswith("no verdict yet") and verdict(many(99, 99), True).startswith("OUT: too rare")
    assert verdict(many(100, 100, hours=9)).startswith("no verdict yet") and verdict([]).startswith("no verdict yet")
    assert verdict(many(100, 100, one=laid.replace("2 laid", "32 laid"))) == "OUT: misses no worse once laid"
    assert verdict(many(100, 100, one=laid.replace("91 ms", "501 ms"))) == "OUT: misses in time"
    assert verdict(many(0, 100)) == "OUT: misses laid, no worse once laid"
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        every = list(pairs(sys.stdin))
        show(every)
        print(verdict(every, "--week-over" in sys.argv))
