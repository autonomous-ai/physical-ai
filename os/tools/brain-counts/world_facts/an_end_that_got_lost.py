#!/usr/bin/env python3
"""The hearing says once that somebody has finished speaking (`hearing/turn`, "ended"), and that is good for 500 ms. Whoever looks later never gets it. Does that happen to `pai-world` on a real lamp?

    an_end_that_got_lost.py BUS...      `hearing/turn` and `world/state` of one stretch, plain, .gz or .xz
    an_end_that_got_lost.py --test

`pai-world` shows an end for as long as no newer turn comes, so of each end the record says one of these, within AFTER of it:
got there · the next line's turn stood there within the 500 ms, so it can't have run out, that one took its place · the next line's came later than that, and what was between can't be told · **lost: the world was told on, and never had it** · the world said nothing at all in that time.
And how long after it was said it stood in the world, against the 500 ms. Numbers alone, no ids, no words, no clock times: prints are public.
"""
import base64, collections, json, sys

import a_loudspeakers_line as bus
from looked_there import middle

AFTER, LASTS = 3_000_000, 500_000  # us; `HearingTurn::LASTS`


def count(paths):
    ends, told = {}, collections.defaultdict(list)
    for path in paths:
        for at, _, turn in bus.rows(path, ("hearing/turn",)):
            if turn["state"] == "ended":
                ends.setdefault(turn["line"], at)
    if not ends:
        sys.exit("NOTHING READ: no end on hearing/turn")
    seconds = {second for at in ends.values() for second in range(at // 1_000_000, (at + AFTER) // 1_000_000 + 1)}
    for path in paths:
        for at, _, world in bus.rows(path, ("world/state",), lambda at: at // 1_000_000 in seconds):
            turn = (world.get("signals") or {}).get("turn") or {}
            told[at // 1_000_000].append((at, turn.get("line"), turn.get("state")))
    sums, late = collections.Counter(), []
    for line, at in ends.items():
        views = sorted((view for second in range(at // 1_000_000, (at + AFTER) // 1_000_000 + 1) for view in told[second] if at <= view[0] <= at + AFTER), key=lambda view: view[0])
        first = next((view for view in views if view[1] == line and view[2] == "ended"), None)
        if first:
            late.append((first[0] - at) / 1000)
            sums["got there"] += 1
        else:
            other = next((view[0] - at for view in views if view[1] not in (None, line)), None)
            sums["**lost**" if views and other is None else "the world said nothing then" if other is None else "the next line took its place in time" if other <= LASTS else "the next line came later, can't be told"] += 1
    late.sort()
    return "\n".join(["| \"they've finished speaking\" | |", "|---|---:|", f"| said by the hearing | {len(ends)} |", *(f"| {kind} | {sums[kind]} |" for kind in ("got there", "the next line took its place in time", "the next line came later, can't be told", "**lost**", "the world said nothing then")),
                      f"| stood in the world after, ms, the middle · 99 in 100 · the latest | {f'{middle(late):.0f} · {late[int(len(late) * 0.99)]:.0f} · {late[-1]:.0f}' if late else '–'} |",
                      f"| later than 400 ms, so nearly lost | {sum(one > 400 for one in late)} |"])


def test():
    import os, tempfile
    out = []

    def put(topic, ms, body):
        out.append(json.dumps({"header": {"topic": topic, "at_us": 100_000_000 + 1000 * ms}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}))

    def world(ms, line=None, state=None):
        put("world/state", ms, {"signals": {"turn": {"line": line, "state": state}} if line else {}})

    def turn(ms, line, state):
        put("hearing/turn", ms, {"line": line, "state": state, "since_us": 1})

    turn(0, "a", "speaking"), turn(100, "a", "ended"), world(150, "a", "speaking"), world(180, "a", "ended")
    turn(10_000, "b", "ended"), world(10_450, "b", "ended")
    turn(20_000, "c", "ended"), world(20_100, "c", "speaking"), world(20_700), world(21_500)  # Lost.
    turn(30_000, "d", "ended"), world(30_100, "e", "speaking")
    turn(35_000, "g", "ended"), world(35_100), world(35_900, "h", "speaking")
    turn(40_000, "f", "ended"), world(44_000, "f", "ended")
    world(10_460), world(10_460, "b", "ended")  # Two pictures in one moment, one with no turn.
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "bus.jsonl")
        with open(path, "w") as file:
            file.write("\n".join(out))
        told = count([path])
    for row in ("| said by the hearing | 6 |", "| got there | 2 |", "| the next line took its place in time | 1 |", "| the next line came later, can't be told | 1 |", "| **lost** | 1 |", "| the world said nothing then | 1 |", "| 450 · 450 · 450 |", "nearly lost | 1 |"):
        assert row in told, (row, told)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2:
        sys.exit(__doc__)
    else:
        print(count(sys.argv[1:]))
