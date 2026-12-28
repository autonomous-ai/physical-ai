#!/usr/bin/env python3
"""The thinking is asked what it wants to do when something is new, and is a cat in its own time: how many moves an hour do the two leave together?

    URL=… KEY=… python3 -B asked_when_new.py RECORD [--from 10:07] [--to 18:17] [--each 40] [--rounds 2] [--day YYYY-MM-DD]
    python3 -B asked_when_new.py RECORD --check       asks no model: how often something was new, and how many moments that is
    python3 -B asked_when_new.py --test

RECORD as in with_me.py, whose moments, lines, stand-in for the picture and model this uses. What is new is what_is_new.py's list as the lamp has it (`weigh.rs`): never itself, a
face by its number or a line between others. Each number is counted alone elsewhere; only together do they say what somebody at the next desk sees: **how often it is asked in an
hour, times how often it then says yes.** Asked because something is new it may well say yes more often than by the clock, which is what with_me.py counts.

What it can't say: asked less often, a wish may wait and come with the next question. Those of the record had been asked two and a half seconds before.

**Bars, written before any run:**
- *in the room* and *nobody*, each: **at most 12 moves an hour**
- somebody or something did something: a move or a word in at least half as many of these moments as with the lines of that day. *A cat looks up*
- the old lines must move in at least half as many of these moments as the lamp did, or the print says nothing"""
import argparse, collections, datetime, os, sys, time, urllib.error  # noqa: E401

import what_is_new
import with_me

NEW = {"somebody", "the room", "the picture"}
# As the lamp has it, that somebody talks is no news by itself: only that the room gets busy or quiet.
what_is_new.SOMEBODY -= {"talking", "talking_over", "paused"}
OF_A_LINE = {"talking", "talking_over", "paused"}
of_kind = what_is_new.kind_of
what_is_new.kind_of = lambda entry: "a line between others" if entry.get("kind") in OF_A_LINE else of_kind(entry)
PLACES = ("in the room", "nobody")


def joined(folder, since, until):
    """The moments of with_me.py, each with what was new in it; and how long people were where."""
    news = {at: new for at, _, new, _ in what_is_new.thoughts(folder, since, until)}
    found, hours, last = [], collections.Counter(), None
    for one in with_me.moments(folder, since, until):
        if last and one["at"] - last[0] < 20_000:
            hours[last[1]] += (one["at"] - last[0]) / 3_600_000
        last = (one["at"], one["where"])
        found.append({**one, "new": news.get(one["at"], set()) & NEW})
    was = with_me.texts(with_me.HERE / "was")
    known = [one for one in found if with_me.asks(one, "was", was, was)]
    print(f"{len(found)} whole thoughts, {len(known)} with the opening we know; the others are left out of what is asked, and counted for how often")
    for one in found:
        one["known"] = False
    for one in known:
        one["known"] = True
    return found, hours


def picked(found, each):
    return [(place, one) for place in PLACES for one in with_me.spread([one for one in found if one["where"] == place and one["new"] and one.get("known", True)], each)]


def tell(found, hours, sums):
    print("\n| | it is asked, an hour | the lamp then | that day's lines | **the cat's lines** | **moves an hour** | bar |\n|---|---:|---:|---:|---:|---:|---:|")
    out = {}
    for place in PLACES:
        if not hours[place] or not sums["new", place, "of"]:
            continue
        due = sum(one["where"] == place and bool(one["new"]) for one in found) / hours[place]
        share = lambda way, what="move": sums[way, place, what] / max(sums[way, place, "of"], 1)
        out[place] = due * share("new")
        cells = [f"{sums[way, place, 'move']} of {sums[way, place, 'of']}" for way in ("lamp", "was", "new")]
        print(f"| {place} | {due:.0f} | {' | '.join(cells)} | {out[place]:.0f} | 12{'' if out[place] <= 12 else ', missed'} |")
        does = {way: sums[way, place, "does"] for way in ("was", "new")}
        print(f"|  | a move or a word | | {does['was']} | {does['new']} | | half{'' if 2 * does['new'] >= does['was'] else ', missed'} |")
        if 2 * share("was") < share("lamp"):
            print(f"\n**{place}: it shows nothing,** the old lines move less than half as often as the lamp did.")
    return out


def note(sums, way, place, wished):
    move = any(one in with_me.MOVES for one in wished)
    sums[way, place, "of"] += 1
    sums[way, place, "move"] += move
    sums[way, place, "does"] += move or any(one in ("talk", "when they turn to me") for one in wished)


def run(found, hours, each, rounds, ask=with_me.call):
    was, new = with_me.texts(with_me.HERE / "was"), with_me.texts(with_me.LAMP / "thought")
    sums, failed, calls = collections.Counter(), 0, 0
    for turn in range(rounds):
        for place, one in picked(found, each):
            if not turn:
                note(sums, "lamp", place, one["wished"])
            for way in ("was", "new"):
                messages = with_me.asks(one, "was" if way == "was" else "fact", was, new)
                if messages is None:
                    sums["another opening"] += 1
                    continue
                try:
                    wished = with_me.wishes(ask(messages, one["model"]))
                    failed, calls = 0, calls + 1
                except urllib.error.HTTPError as error:
                    print(f"refused, {error.code}: ended")
                    return tell(found, hours, sums)
                except (OSError, KeyError, ValueError) as error:
                    failed += 1
                    print(f"no answer: {type(error).__name__}")
                    if failed == 2:
                        print("two in a row: ended")
                        return tell(found, hours, sums)
                    time.sleep(20)
                    continue
                if wished is not None:
                    note(sums, way, place, wished)
    print(f"{calls} calls; moments with another opening than the one known: {sums['another opening']}")
    return tell(found, hours, sums)


def test():
    minute = 60_000
    found = [{"at": n * 3_000, "where": "in the room", "new": {"somebody"} if n % 10 == 0 else set(), "wished": ["act"] if n % 2 == 0 else [], "model": "m", "seeing": "a cup", "own": (0, 0, None), "turned": False,
              "seen": True, "here": True, "messages": [("system", "\n".join(with_me.texts(with_me.HERE / "was").values())), ("user", "Now.")]} for n in range(1_200)]
    hours = collections.Counter({"in the room": 1_200 * 3_000 / (60 * minute)})
    old = with_me.texts(with_me.HERE / "was")["steps"]
    # The old lines always move, the cat's never but for one in four.
    asked = iter(range(10_000))
    out = run(found, hours, 40, 1, lambda messages, _: "seeing: x\nactions:" + ("\n- act: nod" if old in messages[0]["content"] or next(asked) % 4 == 0 else " none"))
    assert out == {"in the room": 30.0}, out       # 120 an hour, one in four
    assert what_is_new.kind_of({"kind": "talking"}) == "a line between others" and what_is_new.kind_of({"kind": "arrived"}) == "somebody"
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="10:07")
    given.add_argument("--to", default="18:17")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--each", type=int, default=40)
    given.add_argument("--rounds", type=int, default=2)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found, hours = joined(given.record, ms(given.begin), ms(given.to))
    for place in PLACES:
        its = [one for one in found if one["where"] == place]
        new = [one for one in its if one["new"]]
        if hours[place]:
            print(f"{place}: {60 * hours[place]:.0f} min, {len(its)} thoughts, something new in {len(new)}, {len(new) / hours[place]:.0f} an hour; the lamp moved in {sum(any(act in with_me.MOVES for act in one['wished']) for one in new)} of them")
    calls = 2 * given.rounds * len(picked(found, given.each))
    print(f"at most {calls} calls")
    if given.check:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(found, hours, given.each, given.rounds)


if __name__ == "__main__":
    main()
