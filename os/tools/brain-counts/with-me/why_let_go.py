#!/usr/bin/env python3
"""Of the questions whether a skill fits, 141 of 607 were let go without an answer because a fact had changed, and 139 of those were asked again within 5 s (tests-9674, 8242724358 on #13331). Which fact was it, and was it worth it?
No model is asked, no word is printed but the names of facts, nothing is written.

    python3 -B why_let_go.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B why_let_go.py --test

For each one let go as `over_facts_changed`, against the very next question:
- **which facts read otherwise** in the two (`why_a_skill_again.py`, numbers and times taken off). Is it none, only a number or a time did, and that is told as such.
- **there and back:** the next question but one, let go or not, reads as the one let go did: the fact was another for a moment only.
- **what the first answer behind it was.** Is it "none", nothing was gained by the haste.
**What it can't say:** what the one let go would have answered.

**Bar, set on 31 December, 10:30, before any run:** a fact is worth taking out of what lets a question go (it would come with the next question) if it alone did so at least 20 times, that is at least a fifth of all of these, and at most 1 in 20 of the first answers behind it is a skill."""
import argparse, collections, datetime, sys  # noqa: E401

import a_skill_by_its_own as own
from with_me import ZONE

again = own.again
FACTS, LEAST, SHARE, PICKS = "over_facts_changed", 20, 5, 20


def let_go(found):
    """[(the reasons, there and back, ms to the next question, the first whole answer behind it or None)]"""
    out = []
    for n, (at, state, how, why) in enumerate(found[:-1]):
        if how != again.LET_GO or why != FACTS:
            continue
        behind = next((one for one in found[n + 1:] if one[2] != again.LET_GO), None)
        back = n + 2 < len(found) and again.why(state, found[n + 2][1]) <= {again.NOTHING, again.MINUTE}
        reasons = frozenset(again.why(state, found[n + 1][1]))
        out.append((reasons, back and not reasons <= {again.NOTHING, again.MINUTE}, found[n + 1][0] - at, behind and behind[2]))
    return out


def show(found):
    gone = let_go(found)
    print(f"{len(found)} questions, {len(gone)} let go as a fact had changed")
    if not gone:
        return print("nothing to say")
    longest = sorted(ms for _, _, ms, _ in gone)
    print(f"from the ask of the one let go to the next one's: {longest[len(longest) // 2] / 1000:.1f} s in the middle, {longest[9 * len(longest) // 10] / 1000:.1f} s nine in ten")
    among, alone, back, picked, known = (collections.Counter() for _ in range(5))
    for reasons, returned, _, answer in gone:
        among.update(reasons)
        if len(reasons) == 1:
            one = min(reasons)
            alone[one] += 1
            back[one] += returned
            known[one] += answer is not None
            picked[one] += answer == again.PICK
    print("\n| what read otherwise | among others | it alone | there and back | the first answer behind it: a skill |\n|---|---:|---:|---:|---:|")
    for one, n in among.most_common():
        print(f"| {one} | {n} | {alone[one]} | {back[one]} | {picked[one]} of {known[one]} |")
    held = [one for one, n in alone.items() if n >= LEAST and SHARE * n >= len(gone) and known[one] and PICKS * picked[one] <= known[one]]
    print("\nworth taking out: " + (", ".join(sorted(held)) or "none by the bar"))
    return held


def test():
    offer = frozenset({"stand-up"})
    state = lambda who, sat=40: (offer, *again.read(f"Now:\nIn view (left): {who}, for 3 s.\nSomeone has been sitting at the desk for {sat} min.\nJust now, oldest first:\n", 0))
    ana, ben = state("Ana"), state("Ben")
    who = "fact: who is in view"
    gone = lambda at, what, why=FACTS: (at, what, again.LET_GO, why)
    found = [gone(0, ana), gone(1_000, ben), (2_000, ana, again.NONE, None), gone(9_000, ana, "over_somebody_spoke"), (10_000, ben, again.PICK, "stand-up")]
    # Ana, Ben and Ana again: the first was there and back, the second not.
    assert let_go(found) == [({who}, True, 1_000, again.NONE), ({who}, False, 1_000, again.NONE)]
    # Only a minute more is no fact that came back, and the last of all has nothing behind it.
    assert let_go([gone(0, ana), (1_000, state("Ana", 41), again.NONE, None), gone(5_000, ana)]) == [({again.MINUTE}, False, 1_000, again.NONE)]
    pair = lambda n, how: [gone(n * 9_000, ana), (n * 9_000 + 1_000, ben, how, None)]
    many = lambda n, picks: [one for i in range(n) for one in pair(i, again.PICK if i < picks else again.NONE)]
    assert show(many(20, 1)) == [who] and show(many(20, 2)) == [] and show(many(19, 0)) == []
    # A fifth of all of these at least.
    other = [one for i in range(100, 181) for one in (gone(i * 9_000, ana), (i * 9_000 + 1_000, state("Ana", 41), again.PICK, None))]
    assert show([*many(20, 0), *other]) == []


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = own.asked(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    show(found)


if __name__ == "__main__":
    main()
