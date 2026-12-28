#!/usr/bin/env python3
"""In 368 of 393 lines somebody was in view and the world couldn't say who had spoken (Light, 28 Dec; the PM's 8157864028: row 4's largest gap). Two causes look alike there: the lips
weren't read, or they were and fit nobody, as whoever spoke sat out of sight. Only the first is a fault of the eyes; in the second the right word is "nobody in view said it".
From the bus's record, by `three_models.py`'s reading; no model is asked, nothing is written down. It prints counts alone: no word, name, id, place or time of day.

    python3 -B who_said_it.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B who_said_it.py --test

Each line of a second or more with a near face in view falls into one row by its lips, and into one column by the world's last word on it.
Lips: *none read* (and then whether any near face was turned to the lamp within 30°) · *read, none fits* · *one fits* · *more than one fits*. A face's lips fit if the middle of its reads
in that line is over 0. World: the face · somebody not in view · it didn't look · it can't tell · not in the record.

**What follows from it,** said before any run, of the lines on which the world can't tell or didn't look (what isn't in the record says nothing):
- *read, none fits* a third or more: the world has the answer and doesn't say it, "nobody in view": World's
- *none read, though one was turned to it* a third or more: the reading is missing where it should work: Look-up's
- *none read, all turned away* a third or more: no lips to see, and nothing to mend in the eyes
- *more than one fits* a third or more: the best of them has to be taken, or none: Look-up's"""
import argparse
import collections
import datetime

import three_models as day_of

LIPS = ("none read, all turned away", "none read, though one was turned to it", "read, none fits", "one fits", "more than one fits")
WORLD = ("the face", "nobody in view", "it didn't look", "it can't tell", "not in the record")
WORDS = {"face": WORLD[0], "nobody_in_view": WORLD[1], "not_looked": WORLD[2]}


def read(rows):
    day = day_of.Day([row for row in rows if row[1] is not None])
    if day.offset is None:
        raise SystemExit("no clock in common: what was in view as a line was said isn't known")
    found, same = collections.Counter(), [0, 0]
    for name, line in day.lines.items():
        if not line["near"]:
            continue
        lips = LIPS[1 if line["turned"] else 0] if not line["read"] else LIPS[min(line["fit"], 2) + 2]
        how = day.said.get(name)
        world = WORLD[4] if how is None else WORDS.get(how[0][0], WORLD[3])
        found[lips, world, min(line["near"], 2)] += 1
        if world == WORLD[0] and line["by"]:
            same[0] += day.track.get(how[0][1], how[0][1]) == line["by"]
            same[1] += 1
    return found, same


def show(found, same):
    for near, name in ((None, "all with a near face"), (1, "one near face"), (2, "two or more")):
        these = collections.Counter()
        for (lips, world, faces), count in found.items():
            if near in (None, faces):
                these[lips, world] += count
        print(f"**{name}, {sum(these.values())}**\n\n| lips | " + " | ".join(WORLD) + " | together |\n|---|" + "---:|" * 6)
        for lips in LIPS:
            row = [these[lips, world] for world in WORLD]
            print(f"| {lips} | " + " | ".join(map(str, row)) + f" | {sum(row)} |")
        silent = [sum(these[lips, world] for world in WORLD[2:4]) for lips in LIPS]
        print("\nof those without a word from the world: " + ", ".join(f"{lips} {count} ({count / max(1, sum(silent)):.0%})" for lips, count in zip(LIPS, silent)) + "\n")
    print(f"where the world names a face and one fits, it is the same one: {same[0]} of {same[1]}")


def test():
    host, zero = 5_000_000, 1_010_000
    rows = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})]
    said = {}

    def line(at, name, word, *faces):
        for ms in range(50, 2000, 250):
            rows.append((zero + at + ms, day_of.FACES, {"faces": [{"id": who, "ymin": 0.1, "ymax": 0.4, "yaw": yaw, "speaking": {"state": "yes", "score": 1, **(
                {} if fit is None else {"lips": {"fit": fit, "end_us": (zero + at + 1000) * 1000 - host}})}} for who, yaw, fit in faces]}))
        rows.append((zero + at + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": (zero + at) * 1000 - host, "sound": {"for_ms": 2000}}))
        rows.append((zero + at + 2100, day_of.VERDICT, {"line": name, "at_us": (zero + at + 2100) * 1000 - host, "settled": True, "called": {"open": False}}))
        if word:
            said[name] = word
    line(0, "l-1", ("face", "f1"), ("f1", 0.1, 1.0), ("f2", 0.1, -1.0))
    line(5000, "l-2", (None, None), ("f1", 0.1, None))
    line(10_000, "l-3", None, ("f1", 0.9, None))
    line(15_000, "l-4", ("nobody_in_view", None), ("f1", 0.1, -1.0))
    line(20_000, "l-5", ("not_looked", None), ("f1", 0.1, 1.0), ("f2", 0.1, 2.0))
    line(25_000, "l-6", None)
    rows.append((zero + 40_000, day_of.WORLD, {"people": [{"track": "f1", "ids": ["f1"]}, {"track": "f2", "ids": ["f2"]}], "said": said}))
    found, same = read(sorted(rows, key=lambda row: row[0]))
    assert found == {(LIPS[3], WORLD[0], 2): 1, (LIPS[1], WORLD[3], 1): 1, (LIPS[0], WORLD[4], 1): 1, (LIPS[2], WORLD[1], 1): 1, (LIPS[4], WORLD[2], 2): 1}, found
    assert same == [1, 1]
    show(found, same)
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    show(*read(sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])))


if __name__ == "__main__":
    main()
