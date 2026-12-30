#!/usr/bin/env python3
"""In a talk with somebody the thinking shows `listening` again and again (Moves and `one_act.py`, 29 Dec). Once, as they begin, is right: a person looks up. Is it once for each line they say, or several times in the same one, or while nobody speaks?

    python3 -B once_in_a_talk.py [--act listening] [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] BUS...        BUS: bus.jsonl(.gz) or rec.jsonl, or folders with one in them
    python3 -B once_in_a_talk.py --test

Topics: call/verdict, world/state, act/request, act/progress, hearing/turn. No model, no word, nothing written. An act counts if the thinking asked for it and it began, in a talk somebody had opened (`real_talk.py`). Each is
- *the first of this line*: somebody was speaking, or had ended no more than 2 s before, and it hadn't shown it since they began · *once more in the same line* · *while nobody speaks*, longer after than that
A line is one `line` of `hearing/turn`, from its first word that they speak to its end.

**Set before any run (29 Dec, 21:35).** Of those in talks, from 15 on: half or more *once more in the same line* or *while nobody speaks*: that's the tic, and what it's told as it wishes for it is looked at there. Under a third: it shows it once a line, as a
listener does, and it stays. Between, or fewer than 15: another day."""
import argparse
import collections
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import real_talk  # noqa: E402

ZONE, NEAR_MS = real_talk.ZONE, 2_000
FIRST, AGAIN, SILENT, OUTSIDE = ROWS = ("the first of this line", "once more in the same line", "while nobody speaks", "in no talk that somebody opened")


def lines(told):
    """[[begin, end]] of each line somebody said: by its id, from `speaking` to `ended`; one that never ended is over with its last word."""
    found = {}
    for at, topic, body in told:
        if topic == "hearing/turn" and body.get("line"):
            its = found.setdefault(body["line"], [None, at])
            if its[0] is None and body.get("state") in ("speaking", "resumed"):
                its[0] = at
            its[1] = at
    return sorted([begin, end] for begin, end in found.values() if begin is not None)


def count(told, act):
    told = sorted(told, key=lambda one: one[0])
    *_, what = real_talk.laid_out(told)
    said, asked, seen, shown, out, talks = lines(told), set(), set(), set(), collections.Counter(), set()
    for at, topic, body in told:
        action = body.get("action") or {}
        if topic == "act/request" and body.get("from") == "thought" and (action.get("what") or "").removeprefix("act.") == act:
            asked.add(body.get("id"))
        elif topic == "act/progress" and body.get("id") in asked and body.get("id") not in seen and body.get("status") in ("started", "done"):
            seen.add(body["id"])
            if what(at)[0] not in ("somebody's", "not settled yet, later somebody's"):
                out[OUTSIDE] += 1
                continue
            now = [n for n, (begin, end) in enumerate(said) if begin <= at <= end + NEAR_MS]
            if not now:
                out[SILENT] += 1
            else:
                # Of two that overlap the newest: it's the one it would look up at.
                out[AGAIN if now[-1] in shown else FIRST] += 1
                shown.add(now[-1])
    in_talks = sum(what(begin)[0] in ("somebody's", "not settled yet, later somebody's") for begin, _ in said)
    return out, in_talks


def tell(out, in_talks, act):
    print(f"{in_talks} lines in talks that somebody opened\n\n| {act}, that began | |\n|---|---:|")
    for name in ROWS:
        print(f"| {name} | {out[name]} |")
    total, tic = sum(out[name] for name in ROWS[:3]), out[AGAIN] + out[SILENT]
    print("\n" + ("fewer than 15: another day" if total < 15 else f"{100 * tic / total:.0f} of 100 once more or in silence: " + ("the tic" if tic * 2 >= total else "once a line, it stays" if tic * 3 < total else "between, another day")))


def test():
    turn = lambda at, line, state: (at, "hearing/turn", {"line": line, "state": state})
    act = lambda at, name, what="listening", **more: [(at - 10, "act/request", {"id": name, "from": "thought", "action": {"kind": "act", "what": what}, **more}), (at, "act/progress", {"id": name, "status": "started"})]
    told = [(1_000 * n, "world/state", {"conversation_open": 10 <= n < 60}) for n in range(100)] + [(10_000, "call/verdict", {"line": "l-1", "called": {"open": True}, "settled": True})]
    told += [turn(10_000, "l-1", "speaking"), turn(14_000, "l-1", "pausing"), turn(15_000, "l-1", "resumed"), turn(18_000, "l-1", "ended"), turn(30_000, "l-2", "speaking"), turn(33_000, "l-2", "ended"), turn(80_000, "l-3", "speaking"), turn(82_000, "l-3", "ended")]
    for n, (at, what) in enumerate(((11_000, "listening"), (16_000, "act.listening"), (19_500, "listening"), (25_000, "listening"), (31_000, "listening"), (32_000, "nod"), (81_000, "listening"))):
        told += act(at, f"s-{n}-0", what)
    told += act(12_000, "x-1", **{"from": "talk"})
    out, in_talks = count(told, "listening")
    assert out == {FIRST: 2, AGAIN: 2, SILENT: 1, OUTSIDE: 1} and in_talks == 2, (out, in_talks)
    tell(out, in_talks, "listening")
    tell(collections.Counter({FIRST: 12, AGAIN: 3, SILENT: 1}), 20, "listening")
    tell(collections.Counter({FIRST: 6, AGAIN: 8, SILENT: 4}), 20, "listening")
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--act", default="listening")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given.add_argument("bus", nargs="*")
    given = given.parse_args()
    if given.test:
        test()
    else:
        ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000
        begin, end = ms(given.begin), ms(given.to)
        real_talk.WANTED = (*real_talk.WANTED, "hearing/turn")
        tell(*count([row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end], given.act), given.act)
