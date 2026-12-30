#!/usr/bin/env python3
"""With somebody near and others talking the lamp is asked with every thought what it wants to do, and moves 106 times an hour (`why_it_moved.py`, 1025-2824, 29 Dec). A sentence is nothing new to it (`weigh.rs`): it is asked
because it takes somebody to be *with it* (`View::with_it`). By what, and what did the world know at that moment of whom they talk to?

    python3 -B who_is_with_it.py RECORD [--day YYYY-MM-DD] [--from 08:02] [--to 18:57]        RECORD: the folder with `day.*.jsonl`
    python3 -B who_is_with_it.py --test

No model is asked, no word is printed, nothing is written. Only steps that were asked, each in one row by the first that holds:
- *a talk with it is open* (`conversation_open`) · *a hand on it* · *only a face is turned to it* (`facing_lamp`) · *none by `world/state`*: its voice answers or owes something, or something new had come
and in one column by `talking_to`, what the world knew of the newest line: for the lamp, to each other, or not known. Beside it how long ago a line was last for it or its name was called.

**Set before the run.** "Only a face is turned to it" and "to each other" together bring a third or more of the moves with somebody near: then the fact that is missing in `with_it` is that one, and the lamp is asked there as in
its own time, when something new has come. "A talk is open" and "to each other" bring more than that: then it is the end of a talk, and that is another piece. Neither: the world doesn't know whom they talk to, and that is where it
is mended."""
import argparse
import collections
import datetime

from with_me import MOVES, ZONE, of, rows, told, where, wishes

ONLY_THINKS = "You have weighed all that came"
BY = ("a talk with it is open", "a hand on it", "only a face is turned to it", "none by world/state")
TO = ("lamp", "each_other", "unknown")
AGO = ((10_000, "under 10 s"), (30_000, "10 to 30 s"), (60_000, "30 to 60 s"), (float("inf"), "a minute or more"))


def by(world):
    if world.get("conversation_open"):
        return BY[0]
    if of(world, "self", "hand", "pushed") is True or of(world, "signals", "head", "hand") is True:
        return BY[1]
    return BY[2] if (world.get("facing_lamp") or 0) > 0 else BY[3]


def count(folder, since, until):
    parts, worlds, asked = {}, {}, {}
    steps, moves, ago, minutes = (collections.Counter() for _ in range(4))
    seen, talks = set(), collections.Counter()
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1:
            messages = of(row, "words", "messages") or []
            asked[name] = (row["at_ms"], told(messages[-1].get("content"), parts) or "" if messages else "")
        elif what == "answered" and name in asked:
            (at, moment), world = asked.pop(name), worlds.pop(name, {})
            wished = wishes(of(row, "words", "text"))
            if wished is None or not since <= at < until:
                continue
            # Every wish to say something, wherever people are: while a talk is open it is asked at each thought, and wishes the same again.
            if "talk" in wished and ONLY_THINKS not in moment:
                talks[f"wishes to speak: {'while a talk is open' if world.get('conversation_open') else 'in no talk'}, they talk to: {world.get('talking_to') or 'unknown'}"] += 1
            if where(world) != "with me":
                continue
            seen.add(at // 60_000)
            if ONLY_THINKS in moment:
                steps["only thinks"] += 1
                continue
            to = world.get("talking_to") if world.get("talking_to") in TO else "unknown"
            key, moved = (by(world), to), any(kind in MOVES for kind in wished)
            steps[key] += 1
            moves[key] += moved
            called = of(world, "heard", "called_ms_ago")
            late = next(name_ for most, name_ in AGO if (called if isinstance(called, (int, float)) else float("inf")) <= most)
            ago[key[0], late] += moved
    minutes["with me"] = len(seen)
    minutes.update(talks)
    return steps, moves, ago, minutes


def tell(steps, moves, ago, minutes):
    all_moves = sum(moves.values())
    print(f"with somebody near, {minutes['with me']} min: asked {sum(n for key, n in steps.items() if key != 'only thinks')}, only thinking {steps['only thinks']}, moves {all_moves}\n")
    print("| it takes somebody to be with it by | " + " | ".join(f"they talk to: {to}" for to in TO) + " |\n|---|" + "---:|" * len(TO))
    for row in BY:
        print(f"| {row} | " + " | ".join(f"{moves[row, to]} moves of {steps[row, to]}" for to in TO) + " |")
    print("\n| its moves, by how long ago its name was called | " + " | ".join(name for _, name in AGO) + " |\n|---|" + "---:|" * len(AGO))
    for row in BY:
        print(f"| {row} | " + " | ".join(str(ago[row, name]) for _, name in AGO) + " |")
    print("\n" + (" · ".join(f"{what}: {n}" for what, n in minutes.items() if what.startswith("wishes")) or "no wish to speak"))
    face, talk = moves[BY[2], "each_other"], moves[BY[0], "each_other"]
    if all_moves:
        print("\n" + ("a face turned to it while they talk to each other: that fact is missing in `with_it`" if face * 3 >= all_moves and face >= talk else
                      "a talk that is still open while they talk to each other" if talk * 3 >= all_moves else "neither has a third: the world doesn't know whom they talk to, or it is something else"))


def test():
    import json
    import pathlib
    import tempfile
    day = []
    for n, (world, text, thinks) in enumerate([({"facing_lamp": 1, "talking_to": "each_other"}, "actions:\n- look: left", False), ({"facing_lamp": 1, "talking_to": "each_other"}, "actions: none", False),
                                               ({"conversation_open": True, "talking_to": "lamp", "heard": {"called_ms_ago": 4_000}}, "actions:\n- act: nod", False), ({"facing_lamp": 1}, "actions:\n- look: left", True),
                                               ({"people_in_view": 2}, "actions:\n- look: left", False)]):
        ask = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 * n}
        day += [{**ask, "what": "facts", "words": {"world": world}}, {**ask, "what": "asked", "facts": {"round": 1}, "words": {"messages": [{"role": "user", "content": ONLY_THINKS if thinks else "Now."}]}},
                {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": text}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = count(folder, 0, 100_000)
    steps, moves, ago, minutes = found
    assert steps == {("only a face is turned to it", "each_other"): 2, ("a talk with it is open", "lamp"): 1, "only thinks": 1}, steps
    assert moves["only a face is turned to it", "each_other"] == 1 and ago["a talk with it is open", "under 10 s"] == 1 and minutes["with me"] == 1
    tell(*found)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="18:57")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    return tell(*count(given.record, ms(given.begin), ms(given.to)))


if __name__ == "__main__":
    main()
