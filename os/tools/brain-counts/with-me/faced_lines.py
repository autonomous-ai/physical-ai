#!/usr/bin/env python3
"""After "what stays is no news" the largest reason for the thinking's moves outside a talk is "somebody said something, turned its way" (`faced_line`): 12 of the 26 that are left (`what_is_left.py`, 29 Dec). Is it a reason of its own?
A line that is for the lamp is told by its verdict, and that alone has it asked (`Fresh::called`). So what `faced_line` adds are the lines that were for somebody else, and those nobody could tell.

    python3 -B faced_lines.py --bus BUS... --record RECORD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B faced_lines.py --test

BUS: files or folders with `world/events`, `call/verdict` and `world/state`. No model, no word, nothing written. Each `faced_line` while no talk was open, by the last settled verdict on its line:
- *for the lamp* · *for somebody else*: a person, a phone, themselves, a pet, the radio · *nobody's or its own voice* · *settled, and to whom isn't said* · *never settled*
Beside it how long after the event its verdict came, or for the lamp the first call, and how often the thinking, asked within ten seconds behind it and by nothing else that is news, wished to move or to say something.

**Set before the run.** Two thirds or more for somebody else or nobody, and of those for the lamp nine in ten with their verdict within two seconds of the event: then the line is no news by itself, its verdict is, and nobody who speaks to
the lamp waits longer than that. If those for the lamp come later than that: it isn't built, as somebody would wait. Fewer than 40 such lines: too few."""
import argparse
import bisect
import collections
import datetime
import json
import os
import pathlib
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "restless")]
import real_talk  # noqa: E402
import what_is_left as left  # noqa: E402
import why_it_moved as why  # noqa: E402
from with_me import MOVES, ZONE, moments  # noqa: E402

LAMP, PERSON, NOBODY, UNSAID, NEVER = ROWS = ("for the lamp", "for somebody else", "nobody's or its own voice", "settled, not to whom", "never settled")
ELSE = ("person", "phone", "self", "pet", "radio")
SOON_US, ASKED_MS = 2_000_000, 10_000


def lines_of(told):
    """[(event ms, row, verdict's lateness in us or None)] of each `faced_line` outside a talk."""
    told = sorted(told, key=lambda one: one[0])
    states = [(at, body.get("conversation_open") is True) for at, topic, body in told if topic == "world/state"]
    clocks, verdicts, called = [at for at, _ in states], collections.defaultdict(list), {}
    for at, topic, body in told:
        # The thinking is asked by the first call, settled or not.
        if topic == "call/verdict" and body.get("line") and (body.get("called") or {}).get("open") is True:
            called.setdefault(body["line"], at)
        if topic == "call/verdict" and body.get("settled") is True and body.get("line"):
            verdicts[body["line"]].append((at, body))
    found = []
    for at, topic, body in told:
        if topic != "world/events" or body.get("kind") != "faced_line":
            continue
        # The state just before it: a line for the lamp opens a talk by itself.
        n = bisect.bisect_right(clocks, at - 3_000) - 1
        if n >= 0 and states[n][1]:
            continue
        its = verdicts.get(body.get("ref"))
        if not its:
            found.append((at, NEVER, None))
            continue
        when, last = its[-1]
        halts = last.get("kind") in ("stop", "pause")
        if (last.get("called") or {}).get("open") is True or halts:
            row, when = LAMP, called.get(body["ref"], when)
        else:
            row = PERSON if last.get("said_to") in ELSE else NOBODY if last.get("said_to") in ("nobody", "own") else UNSAID
        found.append((at, row, (when - at) * 1_000))
    return found


def came_of(found, thoughts):
    """{row: [asked by it alone, moved, wished to speak]}"""
    out = collections.defaultdict(lambda: [0, 0, 0])
    for one in thoughts:
        moment = one["messages"][-1][1]
        news = left.row(one)[1]
        if one["talk"] or why.ONLY_THINKS in moment or news != {"faced_line"}:
            continue
        line = next((line for line in reversed(found) if 0 <= one["at"] - line[0] + 500 <= ASKED_MS), None)
        if line:
            row = out[line[1]]
            row[0], row[1], row[2] = row[0] + 1, row[1] + any(kind in MOVES for kind in one["wished"]), row[2] + ("talk" in one["wished"])
    return out


def tell(found, came):
    print("| said turned its way, no talk open | lines | of 100 | verdict, or call, within 2 s | asked by it alone | wished to move | wished to speak |\n|---|---:|---:|---:|---:|---:|---:|")
    many, soon = collections.Counter(row for _, row, _ in found), collections.Counter(row for _, row, late in found if late is not None and late <= SOON_US)
    for row in ROWS:
        asked, moved, spoke = came.get(row, (0, 0, 0))
        print(f"| {row} | {many[row]} | {100 * many[row] / len(found) if found else 0:.0f} | {soon[row]} | {asked} | {moved} | {spoke} |")
    if len(found) < 40:
        return print("\nfewer than 40 lines: too few")
    others = many[PERSON] + many[NOBODY]
    if others * 3 < len(found) * 2:
        return print("\ntoo many of them for the lamp or untold: not built")
    if soon[LAMP] < 0.9 * many[LAMP]:
        return print("\nthose for the lamp come late: not built, somebody would wait")
    return print("\nit is no news by itself, its verdict is")


def test():
    line = lambda at, name, said_to=None, is_open=False, late=500: [(at, "world/events", {"kind": "faced_line", "ref": name}), *([(at + late, "call/verdict", {"line": name, "settled": True, "called": {"open": is_open}, "said_to": said_to})] if said_to or is_open else [])]
    told = [(1_000 * n, "world/state", {"conversation_open": 50 <= n < 60}) for n in range(100)]
    told += line(10_000, "l-1", "person") + line(20_000, "l-2", is_open=True, late=2_500) + line(30_000, "l-3") + line(55_000, "l-4", "person") + line(70_000, "l-5", "own") + line(80_000, "l-6", "phone")
    told += line(90_000, "l-7", is_open=True, late=4_000) + [(90_300, "call/verdict", {"line": "l-7", "settled": False, "called": {"open": True}})]
    found = lines_of(told)
    assert found == [(10_000, PERSON, 500_000), (20_000, LAMP, 2_500_000), (30_000, NEVER, None), (70_000, NOBODY, 500_000), (80_000, PERSON, 500_000), (90_000, LAMP, 300_000)], found
    page = lambda at, *names, wished=(): {"at": at, "messages": [("user", "Events since the last moment:\n" + "".join(f"  - 0 s ago: {name}\n" for name in names))], "wished": list(wished), "waits": False, "talk": False, "turned": True}
    look = next(iter(MOVES))
    came = came_of(found, [page(10_200, "faced_line", wished=[look, "talk"]), page(20_100, "faced_line", "laughed", wished=[look]), page(30_000, "faced_line"), page(45_000, "faced_line")])
    assert dict(came) == {PERSON: [1, 1, 1], NEVER: [1, 0, 0]}, dict(came)
    tell(found, came)
    tell([(0, PERSON, 0)] * 40 + [(0, LAMP, 0)] * 9 + [(0, LAMP, 3_000_000)], {})
    tell([(0, PERSON, 0)] * 40 + [(0, LAMP, 3_000_000)] * 5, {})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            file.write("\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in told))
        real_talk.WANTED = (*real_talk.WANTED, "world/events")
        assert lines_of(real_talk.rows(folder)) == found
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--record")
    given.add_argument("--from", dest="begin", default="10:44")
    given.add_argument("--to", default="12:38")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = (*real_talk.WANTED, "world/events")
    found = lines_of([row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end])
    return tell(found, came_of(found, moments(given.record, begin, end)))


if __name__ == "__main__":
    main()
