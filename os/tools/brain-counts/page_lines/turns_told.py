#!/usr/bin/env python3
"""The ear says how a line goes on (`hearing/turn`: speaking, pausing, over). Does each change stand in `world/state`, and how soon? On a real lamp's own record.

    turns_told.py --day 2026-12-29 --from 10:44 --to 12:16 {BUS with world/state whole}
    turns_told.py --test

`hearing/turn` is good for half a second: a `pai-world` that stood still for longer passes over what was said meanwhile. On the virtual lamp at five times life that takes 120 ms (30 Dec, one play of 40).
A change that the next one overtook before two more states were told is neither told nor lost: a state says the newest. **Numbers alone: no word, no name, no id.**"""
import argparse
import bisect
import collections
import datetime
import pathlib

import page_lines
import world_true

WAITS = 2_500


def follow(said, states):
    """{state: [ms until it stood there, or "overtaken", or None]} of each change of a line's state.
    A change is a line, its state and since when it is so (`since_us`), once each: the same pause told again is none, nor is an end told again with its words while the next line is under way; a second pause of the same line is another (Learn, 30 Dec)."""
    name = lambda turn: (turn.get("line"), turn.get("state"), turn.get("since_us"))
    changes, known = [], set()
    for at, turn in said:
        if name(turn) not in known:
            known.add(name(turn))
            changes.append((at, name(turn)))
    told = [(at, name(turn)) for at, turn in states]
    times, out, holes = [at for at, _ in told], collections.defaultdict(list), 0
    for n, (at, now) in enumerate(changes):
        behind = bisect.bisect_right(times, at)        # the first state told after it: by that alone it's seen whether anything was on record
        if not times or at < times[0] or at + WAITS > times[-1]:
            continue
        after = next((when for when, one in told[bisect.bisect_left(times, at - world_true.BEFORE):bisect.bisect_right(times, at + WAITS)] if one == now), None)
        if after is None and times[behind] > at + 1_100:
            holes += 1
            continue
        following = changes[n + 1][0] if n + 1 < len(changes) else None
        between = bisect.bisect_left(times, following) - behind if following is not None else 2
        out[now[1]].append(max(0, after - at) if after is not None else "overtaken" if between < 2 else None)
    return out, holes


def show(found, holes):
    print("| the ear says a line is | changes | told within half a second | later | overtaken by the next | never told | nine in ten, ms | the longest, ms |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for state, got in sorted(found.items(), key=lambda one: str(one[0])):
        ms = sorted(one for one in got if isinstance(one, int))
        print(f"| {state} | {len(got)} | {sum(one <= world_true.HALF for one in ms)} | {sum(one > world_true.HALF for one in ms)} | {got.count('overtaken')} | {got.count(None)} | {ms[min(len(ms) - 1, len(ms) * 9 // 10)] if ms else '–'} | {ms[-1] if ms else '–'} |")
    if holes:
        print(f"\n{holes} more with no `world/state` on record for over a second behind them: nobody can say.")
    print(f"\n**{sum(map(len, found.values()))} changes on this lamp, {sum(got.count(None) for got in found.values())} never told.**")


def test():
    t = 1_767_000_000_000
    turn = lambda at, line, state, since=None, **more: (t + at, {"line": line, "state": state, "since_us": since or at, **more})
    has = lambda at, line=None, state=None, since=None: (t + at, {"line": line, "state": state, "since_us": since} if line else {})
    said = [turn(1_000, "l-1", "speaking"), turn(1_100, "l-1", "speaking", 1_000), turn(3_000, "l-1", "ended"), turn(6_000, "l-2", "speaking"), turn(6_050, "l-2", "pausing"), turn(9_000, "l-2", "ended")]
    states = [has(0), has(1_020, "l-1", "speaking", 1_000), has(2_000, "l-1", "speaking", 1_000), has(3_010, "l-1", "ended", 3_000), has(4_000), has(5_000), has(6_060, "l-2", "pausing", 6_050), has(7_000), has(8_000), has(9_600), has(10_000), has(11_000), has(12_000)]
    assert follow(said, states) == ({"speaking": [20, "overtaken"], "ended": [10, None], "pausing": [10]}, 0), follow(said, states)
    # Learn's: one pause on record doesn't stand for two, neither the later for the earlier nor the other way round.
    two = [turn(0, "l", "pausing", 1), turn(180, "l", "resumed"), turn(290, "l", "pausing")]
    ends = [has(3_000), has(4_000)]
    assert follow(two, [has(-10), has(50), has(120), has(310, "l", "pausing", 290), *ends])[0]["pausing"] == [None, 20]
    assert follow(two, [has(-10), has(20, "l", "pausing", 1), has(160, "l", "pausing", 1), has(300), has(330), *ends])[0]["pausing"] == [20, None]
    # An end told again with its words, while the next line is under way, is no change and makes none.
    again = [turn(0, "a", "ended", 1), *(turn(at, "b", "speaking", 100) for at in (100, 200, 300)), turn(310, "a", "ended", 1, words=True), turn(400, "b", "speaking", 100)]
    assert follow(again, [has(-10), has(50, "a", "ended", 1), *(has(at, "b", "speaking", 100) for at in range(120, 1_000, 30)), *ends]) == ({"ended": [50], "speaking": [20]}, 0)
    # Nothing on record for over a second behind it: a hole, whatever stood just before.
    for before in (-10, -151):
        assert follow([turn(0, "l", "ended", 1)], [has(-500), has(before), has(1_300), *ends]) == ({}, 1)
    show(*follow(said, states))
    print("ok")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("bus", nargs="?", type=pathlib.Path)
    ask.add_argument("--day", default="2026-12-29")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--test", action="store_true")
    asked = ask.parse_args()
    if asked.test or not asked.bus:
        return test()
    at = lambda clock: int(datetime.datetime.fromisoformat(f"{asked.day}T{clock}:00").replace(tzinfo=page_lines.ZONE).timestamp() * 1000)
    since, until = at(asked.since), at(asked.until)
    said, states = [], []
    for topic, when, body in world_true.read([asked.bus], since, until, ("hearing/turn", world_true.WORLD)):
        if topic == "hearing/turn":
            said.append((when, {key: body.get(key) for key in ("line", "state", "since_us")}))
        else:        # that one field alone: the whole of it is a gigabyte an hour
            turn = (body.get("signals") or {}).get("turn") or {}
            states.append((when, {key: turn.get(key) for key in ("line", "state", "since_us")}))
    show(*follow(sorted(said, key=lambda one: one[0]), sorted(states, key=lambda one: one[0])))


if __name__ == "__main__":
    main()
