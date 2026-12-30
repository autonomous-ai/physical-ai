#!/usr/bin/env python3
"""Among people the thinking is asked what it wants to do some 150 times an hour, and half of that because its eyes tell that something is "different there now". Is it news each
time? No model, no word is printed, nothing is written.

    python3 -B what_is_different.py RECORD [--from 10:07] [--to 18:17] [--day YYYY-MM-DD]        RECORD: the folder with `day.*.jsonl`
    python3 -B what_is_different.py --test

Each difference as a thought was first told it, while nobody was with it (`with_me.where`), by two things:
- **again**: more than half of its words, short ones left out, stood in one of the differences of the ten minutes before. *The same thing told anew, or the same thing gone and back*
- **about somebody**, who came into the picture or went, or who only sits otherwise: it names a person or a part of one (the words below; they count here and are in no program). *How a colleague sits now is no news to a cat. That one came or
  left is told by the world, as an event of its own.* The rest is about a thing or the light
Beside each how many of those thoughts wished a move, by that day's lamp, and how many had nothing new but this: only those would no longer be asked if it weren't new."""
import collections
import datetime
import re
import sys

import what_is_new
from with_me import MOVES, ZONE, of, rows, told, where, wishes

SOMEBODY = set("person persons people man men woman women someone somebody he she they him her his their hand hands arm arms head face faces hair leaning leans seated "
               "shoulder shoulders gaze smiling wearing shirt posture finger fingers".split())
# Somebody who came into the picture or went out of it, by the words, roughly: "left" alone is a side more often than a leaving.
CAME = re.compile(r"(?i)\b(appeared|appears|entered|enters|arrived|joined|came|comes in|walked|walks|passes|passed|another person|new person|second person|no longer|has left|have left|left the|gone|disappeared|absent|nobody|no one|empty chair)\b")
WITHIN_MS = 600_000
SHORT = 3
WHOM = ("a thing or the light", "somebody came or went", "somebody sits otherwise")


def words(text):
    return {word for word in re.findall(r"[^\W\d_]+", text.lower()) if len(word) > SHORT}


def kind(text, before):
    its = words(text)
    again = any(its and 2 * len(its & one) > len(its) for one in before)
    whom = "somebody came or went" if CAME.search(text) else "somebody sits otherwise"
    return "again" if again else "for the first time", whom if set(re.findall(r"[^\W\d_]+", text.lower())) & SOMEBODY else "a thing or the light"


def differences(folder, since, until):
    """(ms, the kinds of what was told as different first, whether a move was wished, whether nothing else was new) of each such thought in the lamp's own time."""
    others = {at: new for at, _, new, _ in what_is_new.thoughts(folder, since, until)}
    parts, worlds, asked, seen, before, hours, last = {}, {}, {}, set(), collections.deque(), 0.0, None
    out = []
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            world = of(row, "words", "world") or {}
            worlds[name] = where(world), of(world, "room") == "busy"
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            messages, at = of(row, "words", "messages") or [], row["at_ms"]
            now = what_is_new.changes(told(messages[-1].get("content"), parts) or "") if messages else set()
            fresh, seen = now - seen, now
            while before and at - before[0][0] > WITHIN_MS:
                before.popleft()
            kinds = [kind(text, [one for _, one in before]) for text in sorted(fresh)]
            before.extend((at, words(text)) for text in fresh)
            asked[name] = (at, *worlds.pop(name, (None, False)), kinds)
        elif what == "answered" and name in asked:
            at, place, busy, kinds = asked.pop(name)
            wished = wishes(of(row, "words", "text"))
            if wished is None or not since <= at < until:
                continue
            if last and last[1] == "in the room" and at - last[0] < 20_000:
                hours += (at - last[0]) / 3_600_000
            last = (at, place)
            if place == "in the room" and kinds:
                new = others.get(at, set()) & what_is_new.WAYS[what_is_new.BUILT]
                out.append((kinds, any(one in MOVES for one in wished), new <= {"the picture"}, busy))
    return out, hours


def show(found, hours):
    hours = max(hours, 1e-9)
    sums = collections.Counter()
    for kinds, moved, alone, busy in found:
        # One with a difference told for the first time counts as that, and one about a thing as that.
        first = "for the first time" if any(one[0] == "for the first time" for one in kinds) else "again"
        whom = next(whom for whom in WHOM if any(one[1] == whom for one in kinds))
        for key in ((first, whom), ("all", "")):
            sums[key] += 1
            sums[key, "moved"] += moved
            sums[key, "alone"] += alone
            sums[key, "busy"] += alone and busy
    print(f"in the room, {60 * hours:.0f} min\n\n| told as different | | thoughts an hour | of 100 | wished a move, of 100 | nothing else was new, an hour | and the room is busy, an hour |\n|---|---|---:|---:|---:|---:|---:|")
    for key in [(first, whom) for first in ("for the first time", "again") for whom in WHOM] + [("all", "")]:
        n = sums[key]
        print(f"| {key[0]} | {key[1]} | {n / hours:.0f} | {100 * n / max(len(found), 1):.0f} | {100 * sums[key, 'moved'] / n if n else 0:.0f} | {sums[key, 'alone'] / hours:.0f} | {sums[key, 'busy'] / hours:.0f} |")
    return sums


def test():
    assert kind("A blue cup stands beside the keyboard", []) == ("for the first time", "a thing or the light")
    assert kind("The blue cup beside the keyboard is gone", [words("A blue cup stands beside the keyboard")]) == ("again", "a thing or the light")
    assert kind("The man leans back", [words("A blue cup stands beside the keyboard")]) == ("for the first time", "somebody sits otherwise")
    assert kind("A second person appeared on the left", []) == ("for the first time", "somebody came or went") and kind("their left hand is raised", [])[1] == "somebody sits otherwise"
    import json, pathlib, tempfile  # noqa: E401
    saw = 'you looked where you had looked 5 s before, and this is different there now: "{}"'
    day = []
    for n, (text, act) in enumerate((("", ""), (saw.format("a red cup near the lamp"), "\n- act: nod"), (saw.format("a red cup near the lamp"), ""), (saw.format("no red cup near lamp"), ""), (saw.format("his hand on the table"), "\n- look: left"))):
        ask = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 * n}
        day += [{**ask, "what": "facts", "words": {"world": {"people_in_view": 1, "room": "busy" if n == 4 else "quiet"}}}, {**ask, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": text}]}},
                {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: x\nactions:" + (act or " none")}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found, hours = differences(folder, 0, 10_000)
    sums = show(found, hours)
    assert (sums["all", ""], sums["for the first time", "a thing or the light"], sums["for the first time", "somebody sits otherwise"], sums[("all", ""), "moved"]) == (3, 1, 1, 2), sums
    assert sums["again", "a thing or the light"] == 1 and sums[("all", ""), "alone"] == 3 and sums[("all", ""), "busy"] == 1, sums


def main():
    import argparse
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="10:07")
    given.add_argument("--to", default="18:17")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    show(*differences(given.record, ms(given.begin), ms(given.to)))


if __name__ == "__main__":
    sys.exit(main())
