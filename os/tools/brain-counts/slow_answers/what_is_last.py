#!/usr/bin/env python3
"""At a pause two things begin side by side: "are they done?" and, wherever the lamp may be meant, the answer itself (`pai-mind`'s `begun.rs`). Which of them is there last? Time taken from the other wins nothing. `among.py` lays the parts of an answer one behind
the other, so its "without it" can't say.

    python3 -B -I what_is_last.py [--from HH:MM --to HH:MM] JOURNAL...      `pai-mind`'s journal (`-o short-unix` or the ordinary one), plain, gzip or xz; no model, no word, no id printed
    python3 -B -I what_is_last.py --test

By two of its rows for each line that was answered: "its talk was begun beside the question, N ms ago", and "first words N ms, … after it came" (it came with the yes).
  begun with the yes          no such row: the answer could only begin then, so a sooner yes is that much won
  begun before, there first   its first words were written within 60 ms of the yes: a sooner yes wins something, at the most all of it
  begun before, there last    the yes stood there and the answer was still being thought up: a sooner yes wins NOTHING
Then what's won in the first words, at the most, had the yes, or the answer, come 0.1, 0.2 or 0.35 s sooner. *0.35 s is "are they done?" as a whole, in the middle (Builder 4 on #13392, 8257726698).*
**Bar, set before any run:** at least two thirds of the answers lie in the last row: then the yes isn't what they wait for, and nobody works on it for the sake of time. Fewer: it stays worth it. Under 30 answers: no verdict."""
import argparse, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "told_as_finished")]
import changed

BEGUN = re.compile(r"pai-mind: line (\S+): its talk was begun beside the question, (\d+) ms ago")
CAME = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (\d+) ms, the end \d+ ms after it came")
CLOCK = re.compile(r"\b(\d\d:\d\d):\d\d\b")
HANDED_MS, SOONER = 60, (100, 200, 350)
ROWS = ("begun with the yes", "begun before, there first", "begun before, there last")


def answers(lines, begins="00:00", ends="24:00"):
    """(ms it was begun before the yes or None, ms from the yes to its first words) of each line answered."""
    begun, out = {}, []
    for text in lines:
        at = CLOCK.search(text[:40])
        if at and not begins <= at[1] < ends:
            continue
        if found := BEGUN.search(text):
            begun[found[1]] = int(found[2])
        elif found := CAME.search(text):
            out.append((begun.pop(found[1], None), int(found[2])))
    return out


def row_of(one):
    return ROWS[0] if one[0] is None else ROWS[1] if one[1] <= HANDED_MS else ROWS[2]


def won(one, by, what):
    row = row_of(one)
    if what == "yes":
        return 0 if row == ROWS[2] else by
    return min(by, one[1]) if row == ROWS[2] else 0


def middle(some, share=0.5):
    some = sorted(some)
    return some[min(len(some) - 1, int(len(some) * share))] if some else 0


def report(some, out=print):
    if not some:
        return out("no answer in it: NOT COUNTED")
    out(f"{len(some)} answers\n\n| the answer was | of them | of 100 | from the yes to its first words, ms: middle · nine in ten | begun before the yes by, middle |\n|---|---:|---:|---:|---:|")
    for name in ROWS:
        its = [one for one in some if row_of(one) == name]
        after, before = [one[1] for one in its], [one[0] for one in its if one[0] is not None]
        out(f"| {name} | {len(its)} | {100 * len(its) / len(some):.0f} | {middle(after)} · {middle(after, 0.9)} | {middle(before) if before else '-'} |")
    out("\n| that much sooner, ms | the yes: won in the middle · mean | the answer's own first words |\n|---:|---:|---:|")
    for by in SOONER:
        cells = [[won(one, by, what) for one in some] for what in ("yes", "answer")]
        out(f"| {by} | " + " | ".join(f"{middle(cell)} · {sum(cell) / len(cell):.0f}" for cell in cells) + " |")
    last = sum(row_of(one) == ROWS[2] for one in some)
    out("\n**" + (f"under 30 answers: no verdict ({len(some)})" if len(some) < 30 else "the yes isn't what they wait for: it's the answer" if 3 * last >= 2 * len(some) else "worth it: the yes is what many wait for") + "**")


def test():
    line = lambda at, text: f"Dec 31 {at}:05 lamp pai-mind[7]: {text}\n"
    journal = [line("21:02", "pai-mind: line a: its talk was begun beside the question, 340 ms ago"), line("21:02", "pai-mind: line a: whole; first words 420 ms, the end 1900 ms after it came; 0 acts; model 1: asked at 40 ms, begun at 400 ms"),
               line("21:03", "pai-mind: line b: whole; first words 900 ms, the end 1900 ms after it came; 1 acts"), line("21:04", "pai-mind: line c: its talk was begun beside the question, 700 ms ago"),
               line("21:04", "pai-mind: line c: said_whole; first words 12 ms, the end 800 ms after it came; 0 acts; a secret"), line("23:04", "pai-mind: line d: whole; first words 5 ms, the end 800 ms after it came; 0 acts"), line("21:05", "pai-mind: line e: whole; first words none, the end 5 ms after it came; 0 acts")]
    some = answers(journal, "21:00", "22:00")
    assert some == [(340, 420), (None, 900), (700, 12)] and [row_of(one) for one in some] == [ROWS[2], ROWS[0], ROWS[1]], some
    assert [won(one, 350, "yes") for one in some] == [0, 350, 350] and [won(one, 350, "answer") for one in some] == [350, 0, 0]
    said = []
    report(some[:1] * 30 + some[1:], said.append)
    text = "\n".join(said)
    assert "| begun before, there last | 30 | 94 | 420 · 420 | 340 |" in text and "| 350 | 0 · 22 | 350 · 328 |" in text and "secret" not in text, text
    assert said[-1] == "\n**the yes isn't what they wait for: it's the answer**"
    report(some[1:2] * 30 + some[:1] * 20, said.append)
    assert "worth it" in said[-1]
    report(some, said.append)
    assert "no verdict (3)" in said[-1]
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("journals", nargs="*"), asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00"), asks.add_argument("--test", action="store_true")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.journals:
        asks.error("which journals?")
    every = []
    for name in args.journals:
        with changed.opened(name) as file:
            every += answers(file, args.begins, args.ends)
    report(every)


if __name__ == "__main__":
    main()
