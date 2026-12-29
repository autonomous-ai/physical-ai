#!/usr/bin/env python3
"""The second reason for the thinking's moves outside a talk that is left after "what stays is no news": a talk with it has ended (`conversation_over`), 7 of 26 (`what_is_left.py`, 29 Dec). Whose talk was that?

    python3 -B talk_ended.py --bus BUS... --record RECORD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B talk_ended.py --test

BUS: files or folders with `world/events`, `call/verdict` and `world/state`. No model, no word, nothing written. Each `conversation_over` by the talk it ends, as `real_talk.py` has them:
- *somebody's*: a line of it was settled as for the lamp and not taken back · *nobody's*: every call in it was taken back · *not known*: no call seen, or none settled
Beside it how often the thinking was asked by it alone, among what is news from tonight and Wednesday on, and then wished to move or to say something.

**Set before the run.** Two thirds or more of the moves behind nobody's talks: they go with the false calls (Welcome's and Builder 4's pieces for Wednesday), and nothing is built here. Two thirds or more behind somebody's: that somebody has just
finished talking with it is a reason a living thing has too, and it stays; the row then needs another place. Else, or fewer than 5 moves: too few to say."""
import argparse
import collections
import datetime
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import real_talk  # noqa: E402
import what_is_left as left  # noqa: E402
import why_it_moved as why  # noqa: E402
from with_me import MOVES, ZONE, moments  # noqa: E402

ASKED_MS = 10_000
SOMEBODYS, NOBODYS, UNKNOWN = ROWS = ("somebody's", "nobody's", "not known")


def ends(told):
    """[(ms, whose talk ended)]"""
    told = list(told)
    *_, what = real_talk.laid_out(told)
    out = []
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "world/events" and body.get("kind") == "conversation_over":
            # The event and the state that says it come within one look of each other, in either order.
            whose = next((kind for kind in (what(at - back)[0] for back in (600, 1_500, 3_000)) if kind), None)
            out.append((at, SOMEBODYS if whose == "somebody's" else NOBODYS if whose and "nobody's" in whose else UNKNOWN))
    return out


def count(found, thoughts):
    """{whose: [talks, asked by that alone, moved, wished to speak]}"""
    out = {row: [0, 0, 0, 0] for row in ROWS}
    for _, whose in found:
        out[whose][0] += 1
    for one in thoughts:
        # A line said facing it is no news any more from Wednesday on.
        news = left.row(one)[1] - {"faced_line"}
        if one["talk"] or why.ONLY_THINKS in one["messages"][-1][1] or news != {"conversation_over"}:
            continue
        end = next((end for end in reversed(found) if 0 <= one["at"] - end[0] + 500 <= ASKED_MS), None)
        if end:
            row = out[end[1]]
            row[1], row[2], row[3] = row[1] + 1, row[2] + any(kind in MOVES for kind in one["wished"]), row[3] + ("talk" in one["wished"])
    return out


def tell(out):
    print("| the talk that ended was | talks | asked by that alone | wished to move | wished to speak |\n|---|---:|---:|---:|---:|")
    for name, row in out.items():
        print(f"| {name} | " + " | ".join(map(str, row)) + " |")
    moved = sum(row[2] for row in out.values())
    print("\n" + ("fewer than 5 moves: too few" if moved < 5 else "they go with the false calls: nothing to build here" if out[NOBODYS][2] * 3 >= moved * 2 else
                  "somebody has just talked with it: a reason that stays" if out[SOMEBODYS][2] * 3 >= moved * 2 else "both: too few to say"))


def test():
    call = lambda at, line, is_open, settled: (at, "call/verdict", {"line": line, "called": {"open": is_open}, "settled": settled})
    told = [(1_000 * n, "world/state", {"conversation_open": 10 <= n < 20 or 30 <= n < 40 or 50 <= n < 60}) for n in range(80)]
    told += [call(10_000, "l-1", True, True), call(30_000, "l-2", True, False), call(33_000, "l-2", False, True)]
    told += [(at, "world/events", {"kind": "conversation_over"}) for at in (20_000, 39_900, 60_000)]
    found = ends(told)
    assert found == [(20_000, SOMEBODYS), (39_900, NOBODYS), (60_000, UNKNOWN)], found
    look = next(iter(MOVES))
    page = lambda at, *names, wished=(), talk=False: {"at": at, "messages": [("user", "Events since the last moment:\n" + "".join(f"  - 0 s ago: {name}\n" for name in names))], "wished": list(wished), "waits": False, "talk": talk, "turned": True}
    out = count(found, [page(20_500, "conversation_over", "faced_line", wished=[look]), page(40_100, "conversation_over", wished=[look, "talk"]), page(40_200, "conversation_over", "laughed", wished=[look]), page(60_100, "conversation_over", talk=True), page(75_000, "conversation_over")])
    assert out == {SOMEBODYS: [1, 1, 1, 0], NOBODYS: [1, 1, 1, 1], UNKNOWN: [1, 0, 0, 0]}, out
    tell(out)
    tell({SOMEBODYS: [9, 9, 6, 0], NOBODYS: [4, 4, 1, 0], UNKNOWN: [0, 0, 0, 0]})
    tell({SOMEBODYS: [9, 9, 1, 0], NOBODYS: [4, 4, 6, 0], UNKNOWN: [0, 0, 0, 0]})
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--record")
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="14:53")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = (*real_talk.WANTED, "world/events")
    found = ends(row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end)
    return tell(count(found, moments(given.record, begin, end)))


if __name__ == "__main__":
    main()
