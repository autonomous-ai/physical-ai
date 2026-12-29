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
    """{state: [ms until it stood there, or "overtaken", or None]} of each change of a line's state."""
    changes, was = [], None
    for at, turn in said:
        now = turn.get("line"), turn.get("state")
        if now != was:
            changes.append((at, now))
        was = now
    told = [(at, (turn.get("line"), turn.get("state"))) for at, turn in states]
    times, out = [at for at, _ in told], collections.defaultdict(list)
    for n, (at, now) in enumerate(changes):
        first = bisect.bisect_left(times, at - world_true.BEFORE)
        if not times or at < times[0] or at + WAITS > times[-1] or first == len(times) or times[first] > at + 1_100:
            continue        # not recorded there
        after = next((when for when, one in told[first:bisect.bisect_right(times, at + WAITS)] if one == now), None)
        following = changes[n + 1][0] if n + 1 < len(changes) else None
        between = bisect.bisect_left(times, following) - bisect.bisect_right(times, at) if following is not None else 2
        out[now[1]].append(max(0, after - at) if after is not None else "overtaken" if between < 2 else None)
    return out


def show(found):
    print("| the ear says a line is | changes | told within half a second | later | overtaken by the next | never told | nine in ten, ms | the longest, ms |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for state, got in sorted(found.items(), key=lambda one: str(one[0])):
        ms = sorted(one for one in got if isinstance(one, int))
        print(f"| {state} | {len(got)} | {sum(one <= world_true.HALF for one in ms)} | {sum(one > world_true.HALF for one in ms)} | {got.count('overtaken')} | {got.count(None)} | {ms[min(len(ms) - 1, len(ms) * 9 // 10)] if ms else '–'} | {ms[-1] if ms else '–'} |")
    print(f"\n**{sum(map(len, found.values()))} changes on this lamp, {sum(got.count(None) for got in found.values())} never told.**")


def test():
    t = 1_767_000_000_000
    turn = lambda at, line, state: (t + at, {"line": line, "state": state})
    said = [turn(1_000, "l-1", "speaking"), turn(1_100, "l-1", "speaking"), turn(3_000, "l-1", "ended"), turn(6_000, "l-2", "speaking"), turn(6_050, "l-2", "pausing"), turn(9_000, "l-2", "ended")]
    states = [(t, {})] + [(t + at, one) for at, one in ((1_020, {"line": "l-1", "state": "speaking"}), (2_000, {"line": "l-1", "state": "speaking"}), (3_010, {"line": "l-1", "state": "ended"}), (4_000, {}), (5_000, {}), (6_060, {"line": "l-2", "state": "pausing"}), (7_000, {"line": "l-2", "state": "pausing"}), (8_000, {"line": "l-2", "state": "pausing"}), (9_600, {}), (10_000, {}), (11_000, {}), (12_000, {}))]
    assert follow(said, states) == {"speaking": [20, "overtaken"], "ended": [10, None], "pausing": [10]}, follow(said, states)
    show(follow(said, states))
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
            said.append((when, {key: body.get(key) for key in ("line", "state")}))
        else:        # that one field alone: the whole of it is a gigabyte an hour
            turn = (body.get("signals") or {}).get("turn") or {}
            states.append((when, {key: turn.get(key) for key in ("line", "state")}))
    show(follow(sorted(said, key=lambda one: one[0]), sorted(states, key=lambda one: one[0])))


if __name__ == "__main__":
    main()
