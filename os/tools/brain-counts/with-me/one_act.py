#!/usr/bin/env python3
"""35 of the thinking's 57 moves in 76 minutes were one act, `listening` (Moves, 29 Dec, 17:09). Does the build of that evening make it rarer? (the PM, 17:16)

    python3 -B one_act.py RECORD [--act listening] [--day YYYY-MM-DD] [--from 10:44] [--to 12:16]        RECORD: the folder with `day.*.jsonl`, of a build before it
    python3 -B one_act.py --test

No model is asked, no word is printed, nothing is written. Each thought that wished for that act, by whether it would still be asked: as `what_is_left.py` has it, a face alone and what its second look had told included. Beside it all
its other moves, and how often it had wished for the very same within the ten minutes before.

**Set before the run.** Of its wishes for the act outside a talk half or more are no longer asked for this evening: yes, it gets rarer. Under a third: no. Between: a little. Fewer than 20 wishes for it: too few.
**The second table** (the PM, 17:35: does its page tell it, as it chooses, that it did just this a minute ago?): *set before its run,* its page said nothing of it in more than half of the wishes within ten minutes of the same: the missing fact.
Else it's told and does it again: then it's a choice, and what the act is said to show, or that it's asked at each thought of a talk, is looked at."""
import argparse
import collections
import datetime
import re

import what_is_left as left
import why_it_moved as why
from with_me import MOVES, ZONE, moments

EVENING, WEDNESDAY, STAYS, TALK = ROWS = ("not asked from this evening on", "not asked from Wednesday on", "still asked", "in a talk with it, as before")
LATELY_MS = 600_000
DONE, FELL, WISHED, UNTOLD = TOLD = ("told that it did it", "told that it was cut or never made", "only its own wish for it", "nothing of it")


def when(one, looks):
    if one["talk"]:
        return TALK
    kind, news = left.row(one)
    if kind == left.GOES or kind == left.UNKNOWN and looks in (left.SITS, left.PASSED_BUSY):
        return EVENING
    return WEDNESDAY if kind == left.NEWS and news == {"faced_line"} else STAYS


def looked(found):
    """{ms of a thought: what its second look had told}, by `what_is_left.by_its_look` one at a time."""
    out, before = {}, []
    for one in sorted(found, key=lambda one: one["at"]):
        hit = left.by_its_look(([before[-1]] if before else []) + [one])
        alone = left.by_its_look([before[-1]]) if before else {name: [0, 0] for name in left.LOOKS}
        out[one["at"]] = next((name for name in left.LOOKS if hit[name][0] > alone[name][0]), None)
        before.append(one)
    return out


def count(found, act):
    """{row: [wishes for the act, its other wishes to move]}, and how many of the first came within ten minutes of the same."""
    looks, out, again, last = looked(found), {row: [0, 0] for row in ROWS}, 0, None
    for one in sorted(found, key=lambda one: one["at"]):
        if why.ONLY_THINKS in one["messages"][-1][1] or not any(kind in MOVES for kind in one["wished"]):
            continue
        its = any(does.split(": ", 1)[1].split(" ")[0].split(",")[0].rstrip(".") == act for does in one["does"])
        out[when(one, looks[one["at"]])][0 if its else 1] += 1
        if its:
            again += last is not None and one["at"] - last < LATELY_MS
            last = one["at"]
    return out, again


def told_so(found, act):
    """Of the wishes for the act within ten minutes of the same: {(in a talk or not, what its page said of that): how many}. Its page is all it was given, the instructions left out."""
    out, last = collections.Counter(), None
    acts, own = re.compile(rf"your act: \W*(?:[a-z_]+[. ])?{re.escape(act)}\b(?![. ]?\w)[^\n(]*(\([^)\n]*\))?", re.I), re.compile(rf"^- *(?:act|body) *: *\W*{re.escape(act)}\b", re.I | re.M)
    for one in sorted(found, key=lambda one: one["at"]):
        if why.ONLY_THINKS in one["messages"][-1][1] or not any(does.split(": ", 1)[1].split(" ")[0].split(",")[0].rstrip(".") == act for does in one["does"]):
            continue
        if last is not None and one["at"] - last < LATELY_MS:
            page = "\n".join(words for role, words in one["messages"] if role != "system")
            out["in a talk" if one["talk"] else "in no talk", DONE if any(re.search(r"\bdid\b", end) for end in acts.findall(page)) else FELL if acts.search(page) else WISHED if own.search(page) else UNTOLD] += 1
        last = one["at"]
    return out


def tell_told(out):
    print("\n| within ten minutes of the same | " + " | ".join(TOLD) + " |\n|---|---:|---:|---:|---:|")
    for place in ("in a talk", "in no talk"):
        print(f"| {place} | " + " | ".join(str(out[place, told]) for told in TOLD) + " |")
    total, untold, done = sum(out.values()), sum(n for (_, told), n in out.items() if told == UNTOLD), sum(n for (_, told), n in out.items() if told == DONE)
    print("\n" + ("too few" if total < 20 else "a fact is missing: it isn't told that it has just done it" if untold * 2 > total else "it's told that it did it, and does it again: a choice" if done * 2 > total else "neither: most of what it wished for wasn't done, or it has its own wish alone"))


def tell(out, again, act):
    print(f"| of its wishes for a move | {act} | any other |\n|---|---:|---:|")
    for name, (its, other) in out.items():
        print(f"| {name} | {its} | {other} |")
    total, gone = sum(row[0] for name, row in out.items() if name != TALK), out[EVENING][0]
    print(f"\n{act} within ten minutes of the same: {again} of {sum(row[0] for row in out.values())}")
    print("too few" if total < 20 else f"yes, it gets rarer: {100 * gone / total:.0f} of 100 go" if gone * 2 >= total else f"no: {100 * gone / total:.0f} of 100 go" if gone * 3 < total else f"a little: {100 * gone / total:.0f} of 100 go")


def test():
    move = next(iter(MOVES))
    event = lambda *names: "Events since the last moment:\n" + "".join(f"  - 0 s ago: {name}\n" for name in names)
    sits = 'this is different there now: "the man leans forward"\n'
    page = lambda at, text, does="listening", **more: {"at": at, "messages": [("user", text)], "wished": [move], "does": [f"{move}: {does}"], "waits": False, "talk": False, "turned": False, "world": {}, **more}
    found = [page(1_000, event("facing")), page(2_000, sits), page(3_000, sits), page(4_000, event("faced_line")), page(5_000, event("laughed"), "nod"), page(6_000, "", talk=True), page(900_000, event("arrived"), "listening, small"), page(901_000, why.ONLY_THINKS)]
    out, again = count(found, "listening")
    assert out == {EVENING: [2, 0], WEDNESDAY: [1, 0], STAYS: [2, 1], TALK: [1, 0]} and again == 4, (out, again)
    tell(out, again, "listening")
    tell({**out, EVENING: [30, 4]}, 9, "listening")
    did, wish = "What has happened since, oldest first:\n  - 40 s ago, your act: act.listening (did)\n", ("assistant", "actions:\n- act: listening\n")
    # As real pages have it: its own ask with a space behind the kind, any other act with a dot or bare (the first run looked for the dot alone, and found "nothing of it" 68 times of 74).
    # And how it ended stands behind it (Arena, 29 Dec, 18:21: "dropped, busy" had counted as done).
    for words, told in (("act listening (did, your ask)", DONE), ("act.listening (did)", DONE), ("listening (did, 2 times in a row)", DONE), ("act listening (dropped, busy, your ask)", FELL), ("listening (cut, replaced)", FELL),
                        ("act listening (nobody can tell whether it was done, your ask)", FELL), ("act listening (dropped, busy, your ask)\n  - 9 s ago, your act: act listening (did, your ask)", DONE)):
        one = told_so([page(1_000, ""), page(2_000, f"  - 40 s ago, your act: {words}\n")], "listening")
        assert one == {("in no talk", told): 1}, (words, one)
    assert told_so([page(1_000, ""), page(2_000, "your act: act listening_long (did, your ask)")], "listening") == {("in no talk", UNTOLD): 1}
    again_ = [page(1_000, ""), page(2_000, did, talk=True), {**page(3_000, "x"), "messages": [wish, ("user", "x")]}, page(4_000, "your act: nod"), page(5_000, did, "nod"), page(700_000, did)]
    told = told_so(again_, "listening")
    assert told == {("in a talk", DONE): 1, ("in no talk", WISHED): 1, ("in no talk", UNTOLD): 1}, told
    tell_told(told)
    tell_told(collections.Counter({("in a talk", FELL): 30, ("in a talk", DONE): 9}))
    tell_told(collections.Counter({("in a talk", DONE): 30, ("in a talk", WISHED): 0, ("in a talk", UNTOLD): 4, ("in no talk", DONE): 9, ("in no talk", WISHED): 0, ("in no talk", UNTOLD): 1}))
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--act", default="listening")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="10:44")
    given.add_argument("--to", default="12:16")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    found = left.mark(moments(given.record, ms(given.begin), ms(given.to)), left.asks_of(given.record))
    tell(*count(found, given.act), given.act)
    return tell_told(told_so(found, given.act))


if __name__ == "__main__":
    main()
