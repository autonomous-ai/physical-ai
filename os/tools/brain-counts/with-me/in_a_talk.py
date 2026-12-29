#!/usr/bin/env python3
"""While a talk with it is open it is asked at each thought what it wants to do (`View::waits_for_it`), and two thirds of its wishes for `listening` stand there (`one_act.py`, 29 Dec). Outside a talk it is asked once something is new.
How many of its moves in an open talk come when nothing new had happened?

    python3 -B in_a_talk.py RECORD [--act listening] [--day YYYY-MM-DD] [--from 08:02] [--to 12:16]        RECORD: the folder with `day.*.jsonl`
    python3 -B in_a_talk.py --test

No model is asked, no word is printed, nothing is written. Each thought asked while `conversation_open`, in one row by the first that holds:
- *its voice answers or speaks*: the page says so · *something is new*: an event that is news (`what_is_left.py`), or a line of the talk told since the last moment · *a line heard before, read anew*: better words for it, and nobody spoke
  again · *nothing new*
and for the last by how long ago a line was last heard, by anybody.
**What it can't see:** what an answer still owes, where the page doesn't say it. Those stand under *nothing new*.

**Set before the run.** Half or more of its wishes for a move there with nothing new: being asked at each thought is what makes them, and the place to look, after Wednesday, is who really waits in an open talk. Under a third: they come
of what's said, and it stays as it is. Between, or fewer than 40 wishes: another day."""
import argparse
import collections
import datetime

import what_is_left as left
import why_it_moved as why
from with_me import MOVES, ZONE, moments, of

VOICE, NEWS, AGAIN, NOTHING = ROWS = ("its voice answers or speaks", "something is new", "a line heard before, read anew", "nothing new")
ANEW = "A line you were told before, now read a second time"
AGO = ((5_000, "under 5 s"), (15_000, "5 to 15 s"), (60_000, "15 to 60 s"), (float("inf"), "a minute or more, or never"))


def row(one):
    moment = one["messages"][-1][1]
    if left.SAYS[0][1] in moment or of(one["world"], "lamp_last_spoke_ms_ago") == 0:
        return VOICE
    if left.row(one)[1] or why.section(moment, "Heard since the last moment").strip():
        return NEWS
    return AGAIN if why.section(moment, ANEW).strip() else NOTHING


def is_act(one, act):
    return any(does.split(": ", 1)[1].split(" ")[0].split(",")[0].rstrip(".") == act for does in one["does"])


def count(found, act):
    """({row: [asked, wished to move, for the act, wished to speak]}, {how long ago a line was heard: [asked, moves]} of those with nothing new)"""
    out, ago = {name: [0, 0, 0, 0] for name in ROWS}, {name: [0, 0] for _, name in AGO}
    for one in found:
        if not one["talk"] or why.ONLY_THINKS in one["messages"][-1][1]:
            continue
        name, moves = row(one), any(kind in MOVES for kind in one["wished"])
        its = out[name]
        its[0], its[1], its[2], its[3] = its[0] + 1, its[1] + moves, its[2] + is_act(one, act), its[3] + ("talk" in one["wished"])
        if name == NOTHING:
            late = of(one["world"], "heard", "spoke_ms_ago")
            its = ago[next(name for most, name in AGO if (late if isinstance(late, (int, float)) else float("inf")) < most or most == float("inf"))]
            its[0], its[1] = its[0] + 1, its[1] + moves
    return out, ago


def tell(out, ago, act):
    print(f"| in an open talk | asked | wished to move | for {act} | wished to speak |\n|---|---:|---:|---:|---:|")
    for name, its in out.items():
        print(f"| {name} | " + " | ".join(map(str, its)) + " |")
    print("\n| nothing new, and a line was last heard | asked | wished to move |\n|---|---:|---:|")
    for name, its in ago.items():
        print(f"| {name} | {its[0]} | {its[1]} |")
    total, idle = sum(its[1] for its in out.values()), out[NOTHING][1]
    print("\n" + ("fewer than 40 wishes: another day" if total < 40 else f"{100 * idle / total:.0f} of 100 with nothing new: " + ("being asked at each thought makes them" if idle * 2 >= total else "they come of what's said: it stays" if idle * 3 < total else "between: another day")))


def test():
    move = next(iter(MOVES))
    page = lambda text, does="listening", **more: {"at": 0, "messages": [("user", text)], "wished": [move], "does": [f"{move}: {does}"], "waits": True, "talk": True, "turned": True, "world": {"heard": {"spoke_ms_ago": 9_000}}, **more}
    heard = 'Heard since the last moment:\n  - {"text":"so"}\n'
    event = "Events since the last moment:\n  - 0 s ago: laughed\n"
    found = [page(left.SAYS[0][1] + ".\n"), page("", world={"lamp_last_spoke_ms_ago": 0}), page(heard), page(event, "nod"), page(""), page("Events since the last moment:\n  - 0 s ago: facing\n", world={}), page("", talk=False), page(why.ONLY_THINKS)]
    out, ago = count(found, "listening")
    assert out == {VOICE: [2, 2, 2, 0], NEWS: [2, 2, 1, 0], AGAIN: [0, 0, 0, 0], NOTHING: [2, 2, 2, 0]}, out
    # Arena's cases: a thirteenth entry puts a line above the twelve; and a second reading has a heading of its own.
    many = lambda head, line: f"{head} since the last moment:\n  (1 earlier, not told)\n" + f"  - 0 s ago: {line}\n" * 12
    assert [row(page(text)) for text in (many("Heard", '{"text":"so"}'), many("Events", "touch"), "A line you were told before, now read a second time and better:\n  - 2 s ago: so\n")] == [NEWS, NEWS, AGAIN]
    assert ago == {"under 5 s": [0, 0], "5 to 15 s": [1, 1], "15 to 60 s": [0, 0], "a minute or more, or never": [1, 1]}, ago
    tell(out, ago, "listening")
    tell({VOICE: [9, 9, 3, 0], NEWS: [20, 12, 3, 0], AGAIN: [0, 0, 0, 0], NOTHING: [90, 30, 20, 1]}, ago, "listening")
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--act", default="listening")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="12:16")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    return tell(*count(moments(given.record, ms(given.begin), ms(given.to)), given.act), given.act)


if __name__ == "__main__":
    main()
