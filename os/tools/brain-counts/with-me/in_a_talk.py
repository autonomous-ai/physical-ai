#!/usr/bin/env python3
"""While a talk with it is open it is asked at each thought what it wants to do (`View::waits_for_it`), and two thirds of its wishes for `listening` stand there (`one_act.py`, 29 Dec). Outside a talk it is asked once something is new.
How many of its moves in an open talk come when nothing new had happened?

    python3 -B in_a_talk.py RECORD [--act listening] [--day YYYY-MM-DD] [--from 08:02] [--to 12:16]        RECORD: the folder with `day.*.jsonl`
    python3 -B in_a_talk.py --test

No model is asked, no word is printed, nothing is written. Each thought asked while `conversation_open`, in one row by the first that holds:
- *its voice answers or speaks*: the page says so · *something is new*: an event that is news (`what_is_left.py`), or a line for the lamp · *a line was heard, and none for it*: with the piece that asks nothing
  either, but it stays out of the bar, as it was parted from the row before only after a first run (29 Dec, 21:10) · *a line heard before, read anew*: better words for it, and nobody spoke
  again · *nothing new*
and for the last by how long ago a line was last heard, by anybody.
**The second table parts those with nothing new** (Arena, 29 Dec, 20:54: the half could be reached with not one wish that taking the open talk away would stop): *still asked*, as there's a hand on it, somebody in need, or
an answer it is at or looking up · *somebody speaks just then* · *only the talk is open* · *not known*: the record has no `signals`. The piece as it is built (`brain-loop/an-open-talk-waits-for-nobody`, `waits_for_it`) takes away the second
and the third. In the run of 21:01 the second stood under *still asked*, as if a line under way kept the ask: that was proposed and isn't in the piece.

**Set before the run,** and since 29 Dec, 21:00, by those two rows together and not by *nothing new*, which makes it harder to reach: half or more of its wishes for a move there: being asked at each thought is what makes them, and the place to look, after Wednesday, is who really waits in an open talk. Under a third: they come
of what's said, and it stays as it is. Between, or fewer than 40 wishes: another day."""
import argparse
import collections
import datetime
import re

import what_is_left as left
import why_it_moved as why
from with_me import MOVES, ZONE, moments, of, with_it

VOICE, NEWS, OTHERS, AGAIN, NOTHING = ROWS = ("its voice answers or speaks", "something is new", "a line was heard, and none for it", "a line heard before, read anew", "nothing new")
ANEW = "A line you were told before, now read a second time"
AGO = ((5_000, "under 5 s"), (15_000, "5 to 15 s"), (60_000, "15 to 60 s"), (float("inf"), "a minute or more, or never"))


def row(one):
    moment = one["messages"][-1][1]
    if left.SAYS[0][1] in moment or of(one["world"], "lamp_last_spoke_ms_ago") == 0:
        return VOICE
    if left.row(one)[1]:
        return NEWS
    if why.section(moment, "Heard since the last moment").strip():
        return OTHERS
    return AGAIN if why.section(moment, ANEW).strip() else NOTHING


KEEPS, SPEAKS, ALONE, UNKNOWN = REASONS = ("still asked: an answer, a hand, a need", "somebody speaks just then, or their line is being read", "only the talk is open", "not known")


def reason(one):
    """Of one with nothing new: whether something else than the open talk has it asked, by the facts `View::waits_for_it` goes by, and a line under way."""
    signals = one["world"].get("signals")
    if not isinstance(signals, dict):
        return UNKNOWN
    if with_it({**one["world"], "conversation_open": False, "facing_lamp": 0}) or signals.get("looking") or signals.get("talk"):
        return KEEPS
    return SPEAKS if signals.get("line") or one["world"].get("someone_talking") is True else ALONE


GOES, STAYS, OPEN = BRANCH = ("no longer asked", "asked as before", "not known")


def by_the_branch(one):
    """Whether the piece would still ask it, by its own two conditions and nothing of the rows above (Brain Loop, 29 Dec, 21:18): `waits_for_it`, an answer its voice is at or owes, a hand, a need; and `is_due`, something new, a line for the
    lamp or what its second look found among it. How somebody sits or turns, and a line said turned its way, are no news with the builds it stands on."""
    signals = one["world"].get("signals")
    if not isinstance(signals, dict):
        return OPEN
    moment = one["messages"][-1][1]
    waits = with_it({**one["world"], "conversation_open": False, "facing_lamp": 0}) or signals.get("looking") or signals.get("talk") or left.SAYS[0][1] in moment
    busy = one["world"].get("room") == "busy"
    looks = [set(re.findall(r"[a-z]+", words.lower())) & why.differs.SOMEBODY for words in why.DIFFERENT.findall(moment)]
    found = any(not somebody for somebody in looks) or not busy and any(why.differs.CAME.search(words) for words in why.DIFFERENT.findall(moment))
    news = left.row(one)[1]
    if waits or found or news - {"faced_line"}:
        return STAYS
    if "faced_line" not in news:
        return GOES
    # Said turned to the lamp: one for somebody else asks nothing, and one of which nobody could tell whom it was for asks once (Arena, 29 Dec, 21:56). Without a word on that the page doesn't decide it.
    heard = why.section(moment, "Heard since the last moment")
    return STAYS if "nobody could tell whom" in heard else GOES if "said_to" in heard else OPEN


def is_act(one, act):
    return any(does.split(": ", 1)[1].split(" ")[0].split(",")[0].rstrip(".") == act for does in one["does"])


def count(found, act):
    """Four tables. ({row: [asked, wished to move, for the act, wished to speak]}, {how long ago a line was heard: [asked, moves]} of those with nothing new, {why it would be asked all the same or not: [asked, moves, for the act, to speak]} of them, {by the piece's own conditions: the same four} of all)"""
    out, ago, parted, branch = {name: [0, 0, 0, 0] for name in ROWS}, {name: [0, 0] for _, name in AGO}, {name: [0, 0, 0, 0] for name in REASONS}, {name: [0, 0, 0, 0] for name in BRANCH}
    for one in found:
        if not one["talk"] or why.ONLY_THINKS in one["messages"][-1][1]:
            continue
        name, moves = row(one), any(kind in MOVES for kind in one["wished"])
        for its in (out[name], branch[by_the_branch(one)]):
            its[0], its[1], its[2], its[3] = its[0] + 1, its[1] + moves, its[2] + is_act(one, act), its[3] + ("talk" in one["wished"])
        if name == NOTHING:
            its = parted[reason(one)]
            its[0], its[1], its[2], its[3] = its[0] + 1, its[1] + moves, its[2] + is_act(one, act), its[3] + ("talk" in one["wished"])
            late = of(one["world"], "heard", "spoke_ms_ago")
            its = ago[next(name for most, name in AGO if (late if isinstance(late, (int, float)) else float("inf")) < most or most == float("inf"))]
            its[0], its[1] = its[0] + 1, its[1] + moves
    return out, ago, parted, branch


def tell(out, ago, parted, branch, act):
    print(f"| in an open talk | asked | wished to move | for {act} | wished to speak |\n|---|---:|---:|---:|---:|")
    for name, its in out.items():
        print(f"| {name} | " + " | ".join(map(str, its)) + " |")
    print("\n| nothing new, and a line was last heard | asked | wished to move |\n|---|---:|---:|")
    for name, its in ago.items():
        print(f"| {name} | {its[0]} | {its[1]} |")
    print(f"\n| nothing new, and without the open talk it is | asked | wished to move | for {act} | wished to speak |\n|---|---:|---:|---:|---:|")
    for name, its in parted.items():
        print(f"| {name} | " + " | ".join(map(str, its)) + " |")
    print(f"\n| all of them, by the piece's own conditions | asked | wished to move | for {act} | wished to speak |\n|---|---:|---:|---:|---:|")
    for name, its in branch.items():
        print(f"| {name} | " + " | ".join(map(str, its)) + " |")
    total, idle = sum(its[1] for its in out.values()), parted[ALONE][1] + parted[SPEAKS][1]
    if total and parted[UNKNOWN][1] * 10 > total:
        return print("\nmore than one wish in ten not known: no verdict")
    print("\n" + ("fewer than 40 wishes: another day" if total < 40 else f"{100 * out[NOTHING][1] / total:.0f} of 100 with nothing new, {100 * idle / total:.0f} of 100 that the piece takes away: " + ("being asked at each thought makes them" if idle * 2 >= total else "they come of what's said: it stays" if idle * 3 < total else "between: another day")))


def test():
    move = next(iter(MOVES))
    page = lambda text, does="listening", **more: {"at": 0, "messages": [("user", text)], "wished": [move], "does": [f"{move}: {does}"], "waits": True, "talk": True, "turned": True, "world": {"heard": {"spoke_ms_ago": 9_000}, "signals": {}}, **more}
    heard = 'Heard since the last moment:\n  - {"called":{"open":true},"text":"so"}\n'
    event = "Events since the last moment:\n  - 0 s ago: laughed\n"
    found = [page(left.SAYS[0][1] + ".\n"), page("", world={"lamp_last_spoke_ms_ago": 0}), page(heard), page(event, "nod"), page(""), page("Events since the last moment:\n  - 0 s ago: facing\n", world={}), page("", talk=False), page(why.ONLY_THINKS)]
    out, ago, parted, branch = count(found, "listening")
    assert out == {VOICE: [2, 2, 2, 0], NEWS: [2, 2, 1, 0], OTHERS: [0, 0, 0, 0], AGAIN: [0, 0, 0, 0], NOTHING: [2, 2, 2, 0]}, out
    # Arena's cases: a thirteenth entry puts a line above the twelve; and a second reading has a heading of its own.
    many = lambda head, line: f"{head} since the last moment:\n  (1 earlier, not told)\n" + f"  - 0 s ago: {line}\n" * 12
    assert [row(page(text)) for text in (many("Heard", '{"called":{"open":true},"text":"so"}'), many("Events", "touch"), "A line you were told before, now read a second time and better:\n  - 2 s ago: so\n")] == [NEWS, NEWS, AGAIN]
    assert row(page(many("Heard", '{"called":{"open":false},"text":"so"}'))) == OTHERS
    assert ago == {"under 5 s": [0, 0], "5 to 15 s": [1, 1], "15 to 60 s": [0, 0], "a minute or more, or never": [1, 1]}, ago
    assert parted == {KEEPS: [0, 0, 0, 0], SPEAKS: [0, 0, 0, 0], ALONE: [1, 1, 1, 0], UNKNOWN: [1, 1, 1, 0]}, parted
    for signals, more, why_ in (({"looking": [{"line": "l-1"}]}, {}, KEEPS), ({"head": {"hand": True}}, {}, KEEPS), ({"in_need_us": 5}, {}, KEEPS), ({"line": {"id": "l-2"}}, {}, SPEAKS), ({}, {"someone_talking": True}, SPEAKS), ({"in_need_us": 5}, {"someone_talking": True}, KEEPS), ({"talk": {"line": "l-1"}}, {}, KEEPS), ({"looking": [], "head": {"hand": False}, "in_need_us": None}, {}, ALONE)):
        assert reason(page("", world={"signals": signals, **more})) == why_, signals
    # Arena's twenty and twenty: half with nothing new, and not one that would go.
    held = [page(event)] * 20 + [page("", world={"signals": {"in_need_us": 5}})] * 20
    out_, ago_, parted_, branch_ = count(held, "listening")
    assert branch_[STAYS][1] == 40 and branch_[GOES][1] == 0
    assert out_[NOTHING][1] == 20 and parted_[ALONE][1] == parted_[SPEAKS][1] == 0
    tell(out_, ago_, parted_, branch_, "listening")
    tell(out, ago, parted, branch, "listening")
    quiet, busy = {"signals": {}}, {"signals": {}, "room": "busy"}
    faced = "Events since the last moment:\n  - 0 s ago: faced_line (l-1)\n"
    told_to = lambda words: 'Heard since the last moment:\n  - 0 s ago: {"called":{"open":false},"said_to":"' + words + '","text":"so"}\n'
    differs = lambda words: f'this is different there now: "{words}"\n'
    for text, world, told in (("", quiet, GOES), (left.SAYS[0][1], quiet, STAYS), (heard, quiet, STAYS), (heard.replace("true", "false"), quiet, GOES), (heard.replace("true", "false"), {"signals": {"head": {"hand": True}}}, STAYS),
                              (faced, quiet, OPEN), (faced + told_to("said to somebody else"), quiet, GOES),
                              (faced + told_to("nobody could tell whom it was said to"), quiet, STAYS), (told_to("nobody could tell whom it was said to"), quiet, GOES), (differs("a red box"), busy, STAYS), (differs("the man leans back"), quiet, GOES), (differs("another person has appeared"), busy, GOES),
                              (differs("another person has appeared"), quiet, STAYS), ("", {}, OPEN)):
        assert by_the_branch(page(text, world=world)) == told, (text, world, told)
    tell({VOICE: [9, 9, 3, 0], NEWS: [20, 12, 3, 0], OTHERS: [0, 0, 0, 0], AGAIN: [0, 0, 0, 0], NOTHING: [90, 30, 20, 1]}, ago, {KEEPS: [9, 3, 0, 0], SPEAKS: [40, 17, 9, 0], ALONE: [41, 10, 11, 1], UNKNOWN: [0, 0, 0, 0]}, branch, "listening")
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
