#!/usr/bin/env python3
"""Twelve unasked moves an hour is the bar. The lamp thinks some 1,400 times in that hour. From which thoughts do its moves come, and what would be left of them if it
rested until something happens?

    python3 -B whence.py [--from HH:MM] [--to HH:MM] FILE_OR_FOLDER...
    python3 -B whence.py --test

FILE is what restless.py reads, and its reader is used. No model; it prints counts, no word, no id.

A thought is one `thought/step`; `cause` says whether the clock began it or something that happened. **A move** is an act or a look of its own it wishes there (kind `body`,
and none that somebody asked for); what became of it restless.py tells. A thought with two counts once. Where people were is restless.py's: with it, in the room, nobody.

- **so many moves an hour, one in so many thoughts:** what a sentence in its text would have to hold for the bar, and what it holds today
- **if it rested:** a thought of the clock's begins only when something has happened since the last one. What happened is what began a thought of its own then; so this is
  the most that rest can win while each thing that happens still moves it as often as today
- **right behind one another:** how long after a move the next one is wished, for whoever wants to know whether one long unrest or many small ones"""
import collections
import datetime
import os
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import restless

BAR = 12
PLACES = ("with it", "in the room", "nobody")
AWAY = 60_000      # a hole in the recording is no time in which it was still


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, restless.ZONE).strftime("%H:%M")


def seen(found):
    """(where, begun by the clock, moves wished, ms since the thought before) of each thought."""
    place, last, out = "nobody", None, []
    for at, topic, body in found:
        if topic == "world/state":
            place = body
        elif topic == "thought/step":
            moves = sum(action.get("kind") == "body" and not action.get("answers") for action in body.get("actions") or [])
            out.append((place, body.get("cause") == "clock", moves, min(at - last, AWAY) if last else 0, at))
            last = at
    return out


def tell(found):
    thoughts = seen(found)
    print("| where people were | minutes | thoughts an hour | by the clock | moves an hour | of them by the clock | one in so many thoughts | the bar would be one in | if it rested, moves an hour |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    out = {}
    for name in (*PLACES, "to itself, both"):
        its = [one for one in thoughts if one[0] == name or name.startswith("to itself") and one[0] != "with it"]
        hours = sum(one[3] for one in its) / 3_600_000
        if not its or not hours:
            continue
        ticks = [one for one in its if one[1]]
        moves, by_clock = sum(bool(one[2]) for one in its), sum(bool(one[2]) for one in ticks)
        out[name] = (len(its), len(ticks), moves, by_clock)
        print(f"| {name} | {hours * 60:.0f} | {len(its) / hours:.0f} | {len(ticks) / hours:.0f} | {moves / hours:.0f} | {by_clock / hours:.0f} | {len(its) / moves if moves else 0:.0f} | {len(its) / hours / BAR:.0f} | {(moves - by_clock) / hours:.0f} |")
    moved = [one[4] for one in thoughts if one[2]]
    gaps = [(b - a) / 1000 for a, b in zip(moved, moved[1:])]
    if gaps:
        print(f"\nfrom one move it wishes to the next: {statistics.median(gaps):.0f} s in the middle, {sum(gap < 10 for gap in gaps)} of {len(gaps)} within 10 s")
    return out


def test():
    found = [(0, "world/state", "nobody")]
    for n in range(100):
        found.append((n * 2_000, "thought/step", {"cause": "change" if n % 10 == 0 else "clock", "actions": [{"kind": "body" if n % 5 == 0 else "note", "what": "x"}]}))
    found.append((200_000, "world/state", "with it"))
    found += [(200_000 + n * 2_000, "thought/step", {"cause": "clock", "actions": [{"kind": "body", "what": "look_at_face"}, {"kind": "body", "answers": "line-1"}] if n else [{"kind": "body", "answers": "line-1"}]}) for n in range(3)]
    got = tell(found)
    assert got["nobody"] == (100, 90, 20, 10) and got["with it"] == (3, 3, 2, 2) and "in the room" not in got, got
    print("ok")


def main(argv):
    bounds = {"--from": "00:00", "--to": "99:99"}
    while argv and argv[0] in bounds:
        bounds[argv[0]], argv = argv[1], argv[2:]
    if not argv:
        sys.exit(__doc__)
    for file in argv:
        if os.path.isdir(file):
            file = next(path for path in (os.path.join(file, name) for name in ("bus.jsonl", "bus.jsonl.gz")) if os.path.exists(path))
        tell(sorted((row for row in restless.rows(file) if bounds["--from"] <= clock(row[0]) < bounds["--to"]), key=lambda row: row[0]))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
