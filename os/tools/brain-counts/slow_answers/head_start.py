#!/usr/bin/env python3
"""An answer is begun at the pause, while it is still being asked whether they have finished. Where it can be used its first words are nearly there as the line is over. How often is it, and why not?

    head_start.py --journal FILE... [--from HH:MM] [--to HH:MM] RUN...        beside acts.py; RUN and FILE as there
    head_start.py --test

On the lists of 29 Dec the first words took 0.27 s, among people 1.06 (#13122). `acts.py` told of waits, "not to be heard" and "the same request", that are none: the model is asked beside both, and whichever comes first
goes on. So that time is the model's own, of answers that had no head start. This says how many those are, and what became of what was begun.

- `used`          what was begun at the pause is what they heard
- `never begun`   nothing in the journal of one
- anything else   thrown away, by the journal's own code

It prints counts, times, codes and the ends of line ids; no word anybody said."""
import argparse
import collections
import contextlib
import gzip
import io
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import acts as A

S = A.S
USED = re.compile(r"pai-mind: line (\S+): its talk was begun beside the question, (\d+) ms ago")
AWAY = re.compile(r"pai-mind: line (\S+): the talk begun beside the question is thrown away: (\w+)")


def became(names):
    """By line, what became of the answer begun for it: the last word on it."""
    found = {}
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if one := USED.search(text):
                    found[one[1]] = "used"
                elif one := AWAY.search(text):
                    found[one[1]] = one[2]
    return found


def lay_out(every, lines, what):
    kinds = collections.defaultdict(list)
    for one in every:
        first = lines[one["line"]][0]
        if first is not None:
            kinds[what.get(one["line"], "never begun")].append((first, one["all"], one["line"], one["at"]))
    print(f"| what was begun at the pause | answers | first words after it began to answer, ms, the middle | nine in ten | the whole wait, s, the middle | over 4 s |\n|---|---:|---:|---:|---:|---:|")
    for kind, some in sorted(kinds.items(), key=lambda one: -len(one[1])):
        first, whole = [one[0] for one in some], [one[1] for one in some]
        print(f"| {kind} | {len(some)} | {S.middle(first):.0f} | {S.middle(first, 0.9):.0f} | {S.middle(whole) / 1000:.1f} | {sum(ms > S.SLOW_MS for ms in whole)} |")
    print()
    for kind, some in sorted(kinds.items(), key=lambda one: -len(one[1])):
        if kind != "used":
            print(f"{kind}: " + ", ".join(f"{S.clock(at)} {line[-14:]}" for *_, line, at in some[:40]))


def main():
    asks = argparse.ArgumentParser()
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    rows = [row for run in args.runs for row in S.rows(run) if args.begins <= S.clock(row[0])[:5] < args.ends]
    lines, _ = A.told(args.journal)
    every = [one for one in S.answers(rows, *S.journal(args.journal)) if one["line"] in lines]
    print(f"{len(every)} answers said aloud with their journal\n")
    lay_out(every, lines, became(args.journal))


def test():
    with tempfile.NamedTemporaryFile("w", suffix=".log") as file:
        file.write("1.0 lamp pai-mind[1]: pai-mind: line a-1: the talk begun beside the question is thrown away: other_words\n"
                   "2.0 lamp pai-mind[1]: pai-mind: line a-2: the talk begun beside the question is thrown away: something_said\n"
                   "2.5 lamp pai-mind[1]: pai-mind: line a-2: its talk was begun beside the question, 610 ms ago\n")
        file.flush()
        what = became([file.name])
    assert what == {"a-1": "other_words", "a-2": "used"}, what
    every = [{"line": f"a-{n}", "all": 1000 * n, "at": 1_798_000_000_000} for n in (1, 2, 3, 5)]
    shown = io.StringIO()
    with contextlib.redirect_stdout(shown):
        lay_out(every, {"a-1": (900, []), "a-2": (60, []), "a-3": (700, []), "a-5": (None, [])}, what)
    assert "| used | 1 | 60 | 60 | 2.0 | 0 |" in shown.getvalue() and "never begun: " in shown.getvalue() and "a-5" not in shown.getvalue(), shown.getvalue()
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
