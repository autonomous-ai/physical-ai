#!/usr/bin/env python3
"""Fewer questions whether a skill fits, with nothing lost (the PM's measure for all, 8247088539 on #13331, 31 December): every question that a way leaves out is looked up, and its answer read. None of them may have held a new skill.
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B no_skill_is_lost.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B no_skill_is_lost.py --test

**New** is a skill that wasn't picked in the ten minutes before.
**The ways,** played over the times of the same questions, each answer taking as long as the middle one of that stretch:
- **a fact ends none (`31c00b5568`):** a question that a changed fact would break off is answered, and its "none" stands; so the one asked anew for that fact falls away, unless it had a skill on offer that the older one hadn't. *An event still breaks one off, as today.*
- **one at a time, and one behind it:** nothing breaks a question off but words for the lamp. Whatever would have asked anew meanwhile is asked once, as soon as the answer is there, with all that has come till then. So nothing that has changed or happened goes unasked: *a skill can come later, and by how much stands beside it.*
**Left out and new:** a question that today was asked, and answered with a new skill, for which that way asks none, at once or behind the one that runs.
**What it can't say:** what a question that was broken off would have answered, nor whether one asked some seconds later answers the same. `skills` that differ only by chance no replay can show.

**The bar is the PM's: 0 left out that held something new.** One is too many."""
import argparse, collections, datetime, json, pathlib, sys, tempfile  # noqa: E401

import a_skill_is_asked_once as once
import why_a_skill_again as again
from a_skill_by_its_own import asked
from with_me import ZONE, of, rows

AGAIN_MS = 600_000
FACT, WORDS = "over_facts_changed", "over_somebody_spoke"
WAYS = ("a fact ends none", "one at a time, and one behind it")


def how_long(folder, since, until):
    """How long the middle one of the whole answers took, ms, and of ten the ninth."""
    asked_, took = {}, []
    for row in rows(folder):
        name = str(row.get("id", ""))
        if row.get("what") == "asked" and of(row, "facts", "cause") == "skills" and since <= row["at_ms"] < until:
            asked_[name] = row["at_ms"]
        elif row.get("what") == "answered" and name in asked_ and of(row, "facts", "ended") == "whole":
            took.append(row["at_ms"] - asked_.pop(name))
    took.sort()
    return (took[len(took) // 2], took[len(took) * 9 // 10]) if took else (0, 0)


def new_ones(found):
    out, last = set(), {}
    for at, _, how, skill in found:
        if how == again.PICK:
            if at - last.get(skill, -AGAIN_MS) >= AGAIN_MS:
                out.add(at)
            last[skill] = at
    return out


def play(found, origin, took, way):
    """(how many it asks, {when a question was asked today: how much later its like is asked, None for never})"""
    asks, late, free, offer, waits = 0, {}, None, frozenset(), []
    def go(at, those):
        nonlocal asks, free, offer
        asks, free, offer = asks + 1, at + took, those[-1][1][0]
        late.update({one[0]: at - one[0] for one in those})
    for one in found:
        at, why = one[0], origin[one[0]][1]
        # What waited behind an answer that has come since is asked at that moment.
        while waits and free <= at:
            go(free, waits)
            waits = []
        if free is None or at >= free or why == WORDS:
            go(at, waits + [one])
            waits = []
        elif way == 1 or one[1][0] - offer:
            waits.append(one)
        elif why == FACT:
            late[at] = None
        else:
            go(at, waits + [one])
            waits = []
    if waits:
        go(free, waits)
    return asks, late


def show(found, origin, took, hours):
    new, held = new_ones(found), []
    print(f"{len(found)} questions in {60 * hours:.0f} min, {len(found) / hours:.0f} an hour; {len(new)} new skills. An answer takes {took[0] / 1000:.1f} s in the middle, nine of ten at most {took[1] / 1000:.1f}.")
    print("\n| | an hour | fewer | **left out that held something new** | new ones later: the middle, the longest | |\n|---|---:|---:|---:|---:|---|")
    told = []
    for way, name in enumerate(WAYS):
        asks, late = play(found, origin, took[0], way)
        lost = [one for one in found if one[0] in new and late[one[0]] is None]
        later = sorted(late[at] for at in new if late[at])
        held.append(not lost if new else None)
        word = {None: "no verdict, no new skill", True: "HELD", False: "MISSED"}[held[-1]]
        print(f"| {name} | {asks / hours:.0f} | {(len(found) - asks) / hours:.0f} | **{len(lost)}** | {f'{len(later)}: {later[len(later) // 2] / 1000:.0f} s, {later[-1] / 1000:.0f} s' if later else 'none'} | {word} |")
        told += [f"- {name}: {one[3]} at {datetime.datetime.fromtimestamp(one[0] / 1000, ZONE):%H:%M:%S}" for one in lost]
    print("\n" + "\n".join(told))
    return held


def test():
    N, P, G = again.NONE, again.PICK, again.LET_GO
    offer = lambda *names: (frozenset(names), frozenset(), None)
    two = offer("stand-up", "sip")
    found = [(0, two, G, None), (2_000, two, G, None), (4_000, two, P, "sip"), (60_000, two, P, "sip"), (100_000, two, G, None), (101_000, offer("stand-up", "sip", "air"), P, "air"), (200_000, two, G, None), (201_000, two, N, None),
             (300_000, two, G, None), (301_000, two, P, "stand-up"), (400_000, two, G, None), (401_000, two, N, None)]
    why = {2_000: FACT, 4_000: FACT, 101_000: FACT, 201_000: WORDS, 301_000: "over_it_happened", 401_000: FACT}
    origin = {one[0]: (None, why.get(one[0])) for one in found}
    assert new_ones(found) == {4_000, 101_000, 301_000}
    asks, late = play(found, origin, 9_000, 0)
    # The fact's own question is never asked, one with more on offer is, and an event and words break one off.
    assert late[4_000] is None and late[2_000] is None and late[101_000] == 8_000 and late[301_000] == 0 == late[201_000] and late[401_000] is None and asks == 9, (asks, late)
    asks, late = play(found, origin, 9_000, 1)
    assert None not in late.values() and late[2_000] == 7_000 and late[4_000] == 5_000 and late[301_000] == 8_000 and late[401_000] == 8_000 and asks == 11, (asks, late)
    assert show(found, origin, (9_000, 12_000), 1) == [False, True] and show([found[-1]], origin, (9_000, 9_000), 1) == [None, None]
    day = []
    for name, at, back, ended in (("r-1-fits", 100, 7_100, "whole"), ("r-2-fits", 8_000, 9_000, FACT), ("r-3-fits", 9_010, 18_010, "whole")):
        day += [{"what": "asked", "id": name, "at_ms": at, "facts": {"cause": "skills"}}, {"what": "answered", "id": name, "at_ms": back, "facts": {"ended": ended}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        assert how_long(folder, 0, 99_000) == (9_000, 9_000)
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    found = asked(given.record, since, until)
    if not found:
        sys.exit("NOTHING READ: no question on skills in that time")
    whole, gone, _ = once.beside(given.record, since, until)
    show(found, {one[0]: once.begun(one[0], whole, gone) for one in found}, how_long(given.record, since, until), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
