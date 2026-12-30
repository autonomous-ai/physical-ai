#!/usr/bin/env python3
"""The lamp turns to somebody as they begin to say something, before it knows a word. How many of these lines were for it? Out of the bus's record, no model; no name, no id and no word printed.
topics: act/request attention/focus call/verdict world/state

    turned_for_a_line.py --day 2026-12-30 --from 14:40 --to 15:35 BUS…
    turned_for_a_line.py --test

Played over two hours of 30 Dec (8219987007 on #13196), a line heard was the largest reason left once silent glances went by the narrow mark: 108 and 96 an hour. `pai-attention` picks for it whoever is in view with a moving mouth, else whoever is turned to the lamp by the wide mark of 60 degrees.
**A turn** is an `act/request` of `pai-attention`'s to look at somebody, with its `why`. For one that names a line, whose the line was by the *last* `call/verdict` of it:
- *the lamp's* (`called.open`) · *somebody else's* (a person, the phone, themselves, a pet) · *no person's* (a radio, its own voice, nobody spoke) · *nobody could tell*, or no verdict at all
- *with a talk open*: `world/state`'s `conversation_open` as it was asked. Then to look at who speaks is what one does, whoever they mean, so the bar leaves these out
- *far*: the face more than half way from the middle to the side of the picture, by `attention/focus`' aim
**Bars, set before any run,** over 30 turns for a line with no talk open: three quarters and more weren't the lamp's: then turning before a word is known mostly turns to others' talk, and the question is by what it could know sooner. Half and fewer: leave it. Between: said, and no more.
**What it can't say:** whether the turn was seen, or welcome: somebody who speaks beside it may like to be looked at. That's no number."""
import argparse
import bisect
import collections
import datetime
import sys

import glances as gl
import one_thing as ot

ASK, VERDICT = "act/request", "call/verdict"
WHOSE = ("the lamp's", "somebody else's", "no person's", "nobody could tell")
OTHERS, NONE = ("person", "phone", "self", "pet"), ("radio", "own", "nobody")
FAR = 0.25


def whose(verdict):
    if verdict is None:
        return WHOSE[3]
    if (verdict.get("called") or {}).get("open"):
        return WHOSE[0]
    said_to = verdict.get("said_to")
    return WHOSE[1] if said_to in OTHERS else WHOSE[2] if said_to in NONE else WHOSE[3]


def turns(rows):
    """[{why, whose, talk, far}] of each turn asked for"""
    verdicts, talk, aims, asked, seen = {}, [], [], [], set()
    for at, topic, body in rows:
        if topic == VERDICT and body.get("line"):
            verdicts[body["line"]] = body
        elif topic == gl.WORLD:
            if not talk or talk[-1][1] != bool(body.get("conversation_open")):
                talk.append((at, bool(body.get("conversation_open"))))
        elif topic == gl.FOCUS:
            aims.append((at, (body.get("aim") or {}).get("x")))
        elif topic == ASK and body.get("from") == "attention" and body.get("id") not in seen:
            seen.add(body.get("id"))
            args = (body.get("action") or {}).get("args") or {}
            asked.append((at, args.get("why"), args.get("line")))

    def then(some, at):
        n = bisect.bisect_right([one[0] for one in some], at)
        return some[n - 1][1] if n else None
    out = []
    for at, why, line in asked:
        # The focus is said in the same breath, just behind the ask or before it.
        x = then(aims, at + 150)
        out.append({"why": why, "line": line, "whose": whose(verdicts.get(line)) if line else None, "talk": bool(then(talk, at)), "far": x is not None and abs(x - 0.5) > FAR})
    return out


def tell(found, hours):
    print(f"{len(found)} turns to somebody asked for, {len(found) / hours:.0f} an hour\n\n| why | an hour | of these far off the middle | names a line |\n|---|---:|---:|---:|")
    for why, n in collections.Counter(one["why"] for one in found).most_common():
        its = [one for one in found if one["why"] == why]
        print(f"| {why} | {n / hours:.0f} | {sum(one['far'] for one in its) / hours:.0f} | {sum(bool(one['line']) for one in its) / hours:.0f} |")
    print("\n| turns for a line, whose it was | no talk open | · far | a talk open |\n|---|---:|---:|---:|")
    lines = [one for one in found if one["line"] and one["why"] == "heard"]
    quiet = [one for one in lines if not one["talk"]]
    for name in WHOSE:
        its = [one for one in quiet if one["whose"] == name]
        print(f"| {name} | {len(its)} | {sum(one['far'] for one in its)} | {sum(one['whose'] == name for one in lines) - len(its)} |")
    told = [one for one in quiet if one["whose"] != WHOSE[3]]
    others = sum(one["whose"] != WHOSE[0] for one in told)
    share = others / len(told) if told else 0
    said = "too few to say" if len(told) < 30 else "mostly others' talk" if share >= 0.75 else "leave it" if share <= 0.5 else "between"
    print(f"\n- no talk open: {others} of {len(told)} that anybody could tell weren't the lamp's · **{said}**")
    return said


def test():
    def lamp(mine, others, talk=False, x=0.9):
        rows = [(0, gl.WORLD, {"conversation_open": talk})]
        for n in range(mine + others):
            at, line = 1_000 + 10_000 * n, f"l{n}"
            rows += [(at, ASK, {"id": f"a{n}", "from": "attention", "action": {"kind": "body", "what": "look", "args": {"why": "heard", "line": line}}}),
                     (at + 50, gl.FOCUS, {"track": "a", "why": "heard", "aim": {"x": x, "y": 0.5}}),
                     (at + 900, VERDICT, {"line": line, "called": {"open": True}}),
                     (at + 3_000, VERDICT, {"line": line, "called": {"open": n < mine}, "said_to": None if n < mine else "person", "settled": True})]
        return rows
    assert tell(turns(lamp(5, 35)), 1) == "mostly others' talk" and tell(turns(lamp(25, 15)), 1) == "leave it" and tell(turns(lamp(15, 25)), 1) == "between"
    assert tell(turns(lamp(5, 35, talk=True)), 1) == "too few to say", "in a talk it's no question"
    # The last verdict counts, an ask said twice is one, and another part's look is none of these.
    one = turns([*lamp(0, 1), *lamp(0, 1)[1:2], (9_000, ASK, {"id": "b", "from": "thought", "action": {"what": "look"}})])
    assert one == [{"why": "heard", "line": "l0", "whose": WHOSE[1], "talk": False, "far": True}], one
    assert not turns(lamp(1, 0, x=0.6))[0]["far"]
    assert [whose(one) for one in (None, {"called": {"open": False}, "said_to": "radio"}, {"called": {}, "said_to": "not_known"}, {"called": {"open": False}, "said_to": "self"})] == [WHOSE[3], WHOSE[2], WHOSE[3], WHOSE[1]]
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    zone = datetime.timezone(datetime.timedelta(hours=7))
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=zone).timestamp() * 1000 for clock in (given.begin, given.to))
    rows = ot.need(sorted((one for name in given.files for one in ot.messages(name, (ASK, VERDICT, gl.WORLD)) if since <= one[0] <= until), key=lambda one: one[0]), ASK, VERDICT, gl.FOCUS, gl.WORLD)
    tell(turns(rows), (rows[-1][0] - rows[0][0]) / 3_600_000)


if __name__ == "__main__":
    sys.exit(main())
