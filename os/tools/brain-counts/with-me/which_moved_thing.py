#!/usr/bin/env python3
"""Three things that somebody at the desk would see the lamp take up too late: a thing was moved or changed there, and it's told of it only with the next thought, 14, 46 and 127 s later (8261516046 on #13392). "Name those three, and they begin a thought" (the PM, 8261840456). 68 thoughts of that hour had begun so, and most did nothing a friend would have. **Which fact do the three have that the others don't?** No model is asked and no word is printed.

    python3 -B which_moved_thing.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --sheet FOLDER --part desk --marks A.txt B.txt --bus FILE...        as what_would_i_miss.py
    python3 -B which_moved_thing.py --test

**The facts, each one the lamp has as the look comes back:**
- **still:** its head stood at the same place in both pictures of that look, by its joints, within `STILL` of a picture's width. *Else a thing may have "moved" because the lamp did (Mirror PM: most of 137).*
- **by:** somebody was with it, or in view or heard, by the world as the thought began
- **does:** the look says that somebody does something
- **word:** the look's own: gone, moved, changed, lit, open, done
Each thought with letters stands in a row of its own, by its number; all others are only counted.

**Set on 1 January, 01:14, before any run.** What I expect: *somebody moves a thing in front of a lamp that holds still.* So **still and by together** is what would begin a thought. It holds if
1. all of the fitting ones have it, and
2. it begins at most `MOST` thoughts an hour: with the 53 at once and what still falls away of them, more can't be had for 40
*Three are too few to find a rule in. So no other pair is chosen from this print: is it missed, I say so, and the hour with people decides.*"""
import csv, json, sys, datetime, collections, bisect  # noqa: E401

import what_would_i_miss as miss
from what_would_i_miss import ZONE, friend_, interested, lost, where, whose
from with_me import rows

STILL, MOST = 0.02, 10
WORDS = ("gone", "moved", "changed", "lit", "open", "done")


def pictures(folder):
    """{the look's id: (ms of its older picture, ms of its newest)}, only of looks with both"""
    out = {}
    for row in rows(folder):
        facts = row.get("facts") or {}
        its = facts.get("pictures") or []
        if row.get("by") == "stream" and row.get("what") == "asked" and facts.get("cause") == "look" and len(its) > 1 and isinstance(row.get("at_us"), int):
            out[row["id"]] = tuple(row["at_ms"] - (row["at_us"] - at) / 1_000 for at in (min(its), max(its)))
    return out


def its_facts(thoughts, looks, taken, times, poses, worlds):
    """[(the thought, {fact: ...})] of each that a thing moved or changed had begun, by the last such look before it."""
    out, since = [], float("-inf")
    clock = [at for at, _ in worlds]
    for one in thoughts:
        if one["new"] == "looked" and interested.why(one, since, looks, times, poses) == "moved or changed":
            look = [look for look in looks if since < look["ended"] <= one["at"] and (interested.the_find(look["text"]) or ("",))[0] == "moved or changed"][-1]
            said = interested.fields(look["text"])
            both = [whose.pose_at(times, poses, at) for at in taken.get(look["id"], ())]
            off = whose.moved(*both) if len(both) == 2 and all(both) else None
            n = bisect.bisect_right(clock, one["at"]) - 1
            place = where(worlds[n][1]) if n >= 0 else "not known"
            doing = said.get("doing", "").strip().lower()
            word = said.get("thing", "").lower().split(",")[0].split(" ")[0].strip(" *")
            out.append((one, {"off": off, "still": off is not None and off <= STILL, "where": place, "by": place in ("with me", "in the room"),
                              "does": doing not in ("", "no", "none", "nothing", "no."), "word": word if word in WORDS else "another"}))
        since = one["at"]
    return out


def tell(found, letter_of):
    print("| thought | both readers | its head between the two pictures | somebody | does something | the look's word |\n|---|---|---:|---|---|---|")
    begins = lambda fact: fact["still"] and fact["by"]  # noqa: E731
    fitting = []
    for one, fact in found:
        letter = letter_of.get(one["id"])
        if letter:
            off = "not known" if fact["off"] is None else f"{100 * fact['off']:.0f} of 100"
            print(f"| {one['id'].rsplit('-', 1)[-1]} | {letter} | {off} | {fact['where']} | {'yes' if fact['does'] else 'no'} | {fact['word']} |")
        if letter == "fitting":
            fitting.append(begins(fact))
    every = [begins(fact) for _, fact in found]
    print(f"\n{len(found)} thoughts begun by a thing moved or changed: its head stood still in {sum(fact['still'] for _, fact in found)}, not known in {sum(fact['off'] is None for _, fact in found)}; somebody by in {sum(fact['by'] for _, fact in found)}; both in **{sum(every)}**")
    print("by the look's word: " + " · ".join(f"{word} {n}" for word, n in collections.Counter(fact["word"] for _, fact in found).most_common()))
    held = None if not fitting else all(fitting), sum(every) <= MOST
    said = {None: "NO VERDICT, no fitting one", True: "HELD", False: "MISSED"}
    print(f"\n1. all the fitting ones have both, {sum(fitting)} of {len(fitting)}: **{said[held[0]]}**\n2. at most {MOST} thoughts, {sum(every)}: **{said[held[1]]}**")
    return held


def test():
    pose = lambda turned: {**dict.fromkeys(whose.NAMES, 0.0), "base_yaw": turned * whose.WIDE}  # noqa: E731
    look = lambda name, at, thing, doing="no": {"id": name, "taken": at, "at": at, "ended": at + 500, "new": "another", "text": f"changed: yes\nthing: {thing}\nwho: no\ndoing: {doing}\nseen: a desk"}  # noqa: E731
    looks = [look("l-1", 1_000, "moved, a cup", "puts it down"), look("l-2", 20_000, "Changed, a screen"), look("l-3", 40_000, "new, a box")]
    thoughts = [{"id": f"r-{n}", "at": at, "new": "looked", "text": ""} for n, at in ((1, 2_000), (2, 21_000), (3, 41_000))]
    taken = {"l-1": (0, 1_000), "l-2": (1_000, 20_000)}
    found = its_facts(thoughts, looks, taken, [0, 1_000, 20_000], [pose(0), pose(0), pose(0.3)], [(0, {"people_in_view": 1}), (15_000, {})])
    assert [(one["id"], fact["still"], fact["by"], fact["does"], fact["word"]) for one, fact in found] == [("r-1", True, True, True, "moved"), ("r-2", False, False, False, "changed")], found
    assert tell(found, {"r-1": "fitting", "r-2": "needless"}) == (True, True)
    assert tell(found * 11, {"r-2": "fitting"}) == (False, False) and tell(found, {})[0] is None
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    given = miss.given()
    since, until = given.since, given.until
    key = json.loads((given.sheet / "key.json").read_text())
    with open(given.sheet / "doings.csv", encoding="utf-8") as file:
        letter = miss.letters(key, list(csv.DictReader(file)), given.part, [friend_.read_marks(path.read_text(), len(key["rows"]))[0] for path in given.marks])
    _, times, poses = whose.read(given.bus, set())
    friend_.lost_remarks.real_talk.WANTED = friend_.TOPICS
    told = sorted((row for file in given.bus for row in friend_.lost_remarks.real_talk.rows(file) if since - 60_000 <= row[0] < until), key=lambda row: row[0])
    thoughts, looks = lost.the_thoughts(given.record)
    worlds = [(at, body) for at, topic, body in told if topic == "world/state"]
    found = [(one, fact) for one, fact in its_facts(thoughts, looks, pictures(given.record), times, poses, worlds) if since <= one["at"] < until]
    if not (found and times and worlds):
        sys.exit(f"NO COUNT: {len(found)} such thoughts, {len(times)} readings of the joints, {len(worlds)} states of the world")
    return tell(found, {name: letter[at] for at, name, _ in friend_.doings(told) if at in letter})


if __name__ == "__main__":
    main()
