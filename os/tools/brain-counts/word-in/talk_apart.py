#!/usr/bin/env python3
"""Is their talk over? `talk_faded.py` asked it as one question, and the model gave up the one half for the other. So two, of one thing each.

    talk_apart.py --test
    talk_apart.py            # some 220 short calls, four at a time, about a minute; as `talk_faded.py`

`talk_faded.py`, 29 December, 12:32: today's text called 10 and 9 of 25 faded talks over, the new one 23 and 22, but it called 6 and 3 of 25 over that go on, bar 1: a breath of three seconds, and "I'll go and see".

1. `LEFT`, of the words alone, without a time: did they end it (a goodbye), is one of them still waiting for the other, or neither?
2. `BREATH`, of the time alone, only behind "neither": is so long a silence a breath in a talk, or have they fallen silent?

It's over when they ended it, or when nobody waits and they have fallen silent.
Bars, for each of the two rounds, set before the first call: of 25 faded 23 are over · of 25 that go on at most 1 · of 8 that ended with a goodbye a few seconds ago 7. An answer that doesn't come leaves the talk going on. The lists are
`talk_faded.py`'s, so a hold needs lines this hasn't seen (Mirror PM's `talk_fresh.py`)."""
import concurrent.futures
import re
import sys
import urllib.error

import talk_faded as faded
from talk_faded import nobody_talks

LEFT = ("You are given the last words of two people who talked in a room, or of one on the phone. How did they leave it? Look at the last line and at what it answers. Answer with one word.\n"
        "ended: they said goodbye, or thanked and rang off.\n"
        "waiting: something is still to come. A question has no answer yet, or one of them is away for it, looks for it, thinks about it, reads or tries something for the other, or holds the line.\n"
        "neither: the last words told or answered something, and nobody owes the other a word.")
BREATH = "Two people talked with each other in a room, and one of them has just said something that needs no answer. Is what came since a breath in their talk, or have they fallen silent and turned back to their own things? Answer with one word: breath or silent."
OTHER, PHONE = faded.OTHER, faded.PHONE
GOODBYE = ((PHONE, (9, "I'll ring you on Monday."), (4, "Bye, then.")), (OTHER, (12, "I'm off now."), (6, "See you tomorrow!")), (PHONE, (8, "Yes, that's everything."), (3, "Thank you, goodbye.")), (OTHER, (15, "I have to catch my train."), (9, "Safe trip, bye!")),
           (PHONE, (13, "I'll send it today."), (7, "Great, talk soon. Bye.")), (OTHER, (10, "Good night, all."), (5, "Good night!")), (OTHER, (17, "Then till Thursday."), (11, "Till Thursday, bye.")), (PHONE, (11, "No, nothing else."), (5, "Okay, have a good day. Bye bye.")))
SETS = (*faded.SETS, ("goodbye", GOODBYE))


def is_over(asking, case):
    whom, *lines = case
    words = "\n".join(f'- {whom}: "{said}"' for _, said in lines)
    left = nobody_talks.word(asking, LEFT, f"Said:\n{words}", 20)
    if left != "neither":
        return left == "ended", str(left)
    breath = nobody_talks.word(asking, BREATH, f"Nobody has said a word for {lines[-1][0]} seconds.", 20)
    return breath == "silent", f"neither, {breath}"


def run(asking):
    jobs = [(turn, kind, case) for turn in (1, 2) for kind, cases in SETS for case in cases]
    try:
        is_over(asking, jobs[0][2])
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            return list(zip(jobs, pool.map(lambda job: is_over(asking, job[2]), jobs)))
    except urllib.error.HTTPError as error:
        print("refused:", error.code)
        return None


def show(got):
    print("| round | faded: over, bar 23 of 25 | goes on: over, bar at most 1 of 25 | goodbye: over, bar 7 of 8 | between: over, of 5 | |\n|---:|---:|---:|---:|---:|---|")
    held = []
    for turn in (1, 2):
        over = {kind: sum(so for (its, of, _), (so, _) in got if its == turn and of == kind) for kind, _ in SETS}
        held.append(over["faded"] >= 23 and over["goes on"] <= 1 and over["goodbye"] >= 7)
        print(f"| {turn} | {over['faded']} | {over['goes on']} | {over['goodbye']} | {over['between']} | {'held' if held[-1] else 'MISSED'} |")
    print()
    for (turn, kind, case), (so, how) in got:
        if kind != "between" and so == (kind == "goes on"):
            print(f"WRONG {turn} · {kind} · {how} · " + faded.told(case, False)[6:].replace("\n", " "))
    out = "it holds in both rounds: fresh lines next" if all(held) else "it misses: nothing is built"
    print("\n" + out)
    return out


def test():
    right = {f'- {whom}: "{lines[-1][1]}"': kind for kind, cases in SETS for whom, *lines in cases}

    def knows(question, text, _):
        if question == BREATH:
            return "silent" if int(re.search(r"(\d+) seconds", text)[1]) >= 25 else "breath"
        kind, last = right[text.splitlines()[-1]], text
        return "ended" if kind == "goodbye" else "waiting" if kind == "goes on" and re.search(r"\?|wait|hold|look|see\"|think|read|here somewhere|stuck|stay on|Go on|other door|No!", last) else "neither"
    assert show(run(knows)) == "it holds in both rounds: fresh lines next"
    assert show(run(lambda *_: "neither")) == "it misses: nothing is built" and show(run(lambda *_: "ended")) == "it misses: nothing is built"
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(got) if (got := run(nobody_talks.ask)) else sys.exit(1)
