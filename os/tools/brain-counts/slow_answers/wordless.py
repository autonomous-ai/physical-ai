#!/usr/bin/env python3
"""Somebody makes a sound and no word of it is read. Is that somebody speaking to the lamp? How long can one go without a word and still be?

    python3 -B wordless.py RUN...
    python3 -B wordless.py --test

RUN is what slow.py reads. An answer that is ready waits for a new line until something is known of it (whose_turn.py). That no word of it is read so far is
told only at a pause (contract 0.413), though the quick reader has read on all the while. Here, over every line of a record and not only those beside an answer:
of the lines still open at an age, how many had no word yet, and how many of these were for the lamp in the end; the same of those with words, to hold it
against; and apart those that began behind a line for the lamp, where an answer is made or said. Counts and times, no words, no ids."""
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow
import whose_turn

AGES = (500, 1_000, 1_500, 2_000, 3_000, 4_000, 6_000)
# As long after the end of a line for the lamp as nine in ten answers take to begin.
BEHIND = 10_600


def lives(told):
    """Each line: when it began and ended, when a word of it was first read, how many it had, whether it was for the lamp, by its name or not."""
    known = whose_turn.lines(told)
    word, final, named = {}, {}, set()
    for at, topic, body in told:
        name = body.get("line")
        if topic == "hearing/line":
            words = len((body.get("words") or "").split())
            if words and name not in word:
                word[name] = at
            if body.get("final"):
                final[name] = words
        elif topic == "hearing/turn" and body.get("words") and name not in word:
            word[name] = at
        elif topic == "call/verdict" and body["called"]["open"] and body["called"].get("why") == "name":
            named.add(name)
    out = []
    for name, line in known.items():
        ended = next((at for at, state in line["states"] if state == "ended"), None)
        if ended is None or line["verdict"] is None:
            continue
        out.append({"began": line["states"][0][0], "ended": ended, "word": word.get(name), "words": final.get(name, 0), "for_it": line["verdict"][1], "named": name in named})
    return sorted(out, key=lambda one: one["began"])


def table(name, some):
    print(f"{name}: {len(some)} lines, {sum(one['for_it'] for one in some)} for the lamp")
    print("| still open at | no word so far | of these for the lamp | (by its name) | words at its end after all | with words | of these for the lamp |\n|---|---:|---:|---:|---:|---:|---:|")
    out = {}
    for age in AGES:
        there = [one for one in some if one["ended"] - one["began"] >= age]
        bare = [one for one in there if one["word"] is None or one["word"] > one["began"] + age]
        other = [one for one in there if one not in bare]
        out[age] = (len(bare), sum(one["for_it"] for one in bare))
        print(f"| {age / 1000:.1f} s | {len(bare)} | {out[age][1]} | {sum(one['for_it'] and one['named'] for one in bare)} | {sum(one['words'] > 0 for one in bare)} | {len(other)} | {sum(one['for_it'] for one in other)} |")
    print()
    return out


def of_run(told):
    """Its lines, and those of them that began behind a line for the lamp."""
    every = lives(sorted(told, key=lambda one: one[0]))
    calls = [one["ended"] for one in every if one["for_it"]]
    return every, [one for one in every if any(0 <= one["began"] - at <= BEHIND for at in calls)]


def tell(every, behind):
    return table("all", every), table("begun within 10.6 s behind a line for the lamp", behind)


def test():
    us, told = 1_000, []
    # For the lamp, a word after 0.8 s · a murmur of 5 s without one · one for the lamp whose first word is read after 3.5 s.
    for name, began, long, word, for_it in (("a", 1_000, 2_000, 800, True), ("b", 4_000, 5_000, None, False), ("c", 30_000, 4_500, 3_500, True)):
        told += [(at, "hearing/turn", {"line": name, "state": "speaking"}) for at in range(began, began + long, 100)]
        if word:
            told.append((began + word, "hearing/line", {"line": name, "words": "x"}))
        told += [(began + long, "hearing/turn", {"line": name, "state": "ended"}), (began + long, "hearing/line", {"line": name, "final": True, "words": "x y" if word else ""}),
                 (began + long + 50, "call/verdict", {"line": name, "at_us": (began + long + 50) * us, "settled": True, "called": {"open": for_it, **({"why": "name"} if name == "c" else {})}})]
    every, behind = tell(*of_run(told))
    assert every[500] == (3, 2) and every[1_000] == (2, 1) and every[3_000] == (2, 1) and every[4_000] == (1, 0), every
    assert behind[1_000] == (1, 0), behind
    assert [one["named"] for one in lives(sorted(told, key=lambda one: one[0]))] == [False, False, True]
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        together = [], []
        for run in sys.argv[1:]:
            print(f"## {os.path.basename(os.path.normpath(run))}")
            its = of_run(list(slow.rows(run)))
            tell(*its)
            for some, more in zip(together, its):
                some += more
        if sys.argv[2:]:
            print("## all of these together")
            tell(*together)
    else:
        sys.exit(__doc__)
