#!/usr/bin/env python3
"""The world names a face for a line by the lips. Is it the one whose voice that was? With the speaker out of the picture Light-ASD put 5 of 17 single seconds on a listener, and none of 5 whole
stretches (Rooms 16, #13080, 29 Dec). From the evening's build of the 29th the lips are read in soft lines too, and those come from outside the picture more often. `who_said_it.py`'s "the same one"
holds lips against lips and can't see that. The voice's number (CAM++) is another witness.
From the bus's record; no model is asked, nothing is written down. It prints counts alone: no word, name, id, number of a voice, place or time of day.

    python3 -B face_and_voice.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B face_and_voice.py --test

A line of a second or more, for which the world named a face, whose voice has a number. *That voice's face*: the one named most often for the other lines of that voice within ten minutes before
and after, two or more of them and more than half. Then the line's own named face is that one, or another; and of another, whether that voice's face was in view at all.
The voice can be the wrong one too. So soft lines are held against the loud ones of the same day, and not read alone.

**Bars, before any run.** Fewer than 20 have no verdict.
- under 12 dB over the room: the named face is that voice's own in 9 of 10
- and in no more than 1 of 10 fewer than at 12 dB and more
**And where the voices can't say** (on the 28th they could judge 4 of 71; set on the 29th at 10:10, before any day with lips in soft lines): of the soft lines whose named face was read at most 1 in 3 is named
by one second of lips alone. *Why a third:* with the speaker out of the picture one second fell on a listener 5 times of 17, whole stretches 0 of 5; so a third of 5 in 17 is 1 wrong in 10, the bar above, and that
only if every speaker were out of the picture.
If one of them falls in the evening of the 29th, the ear no longer opens the reading (`eyes/src/ears_line.rs`), the same evening."""
import argparse
import collections
import datetime

import three_models as day_of

NEAR_US = 600 * day_of.S
SOFT, LOUD = "under 12 dB", "12 dB and more"


def read(rows):
    rows = [row for row in rows if row[1] is not None]
    day = day_of.Day(rows)
    loud = {body["line"]: body["sound"].get("over_room_db") for _, topic, body in rows if topic == day_of.LINE and body.get("final") and body.get("sound")}
    named, found = [], collections.Counter()
    for name, line in day.lines.items():
        seen_by, face = (day.said.get(name) or ((None, None),))[0]
        band = None if loud.get(name) is None else SOFT if loud[name] < 12 else LOUD
        if band is None:
            continue
        found[band, "lines"] += 1
        found[band, "a face was named"] += seen_by == "face"
        if seen_by == "face" and line["voice"] is not None:
            named.append((line, face, band))
        if seen_by == "face":
            reads = sum(who == face for (who, _), _ in day.near_reads(line["from"], line["end"]))
            found[band, "named by two seconds of lips or more" if reads > 1 else "named by one second alone" if reads else "named, and no read of it here"] += 1
    for line, face, band in named:
        others = collections.Counter(other for one, other, _ in named if one is not line and one["voice"] == line["voice"] and abs(one["from"] - line["from"]) <= NEAR_US)
        own, count = (others.most_common(1) or [(None, 0)])[0]
        if count < 2 or count * 2 <= sum(others.values()):
            found[band, "that voice has no face yet"] += 1
        elif own == face:
            found[band, "its own face"] += 1
        else:
            there = {one for _, faces in day.looks_in(line["from"], line["end"]) for one, *_ in faces}
            found[band, "another, its own in view" if own in there else "another, its own not in view"] += 1
    return found


def show(found):
    rows = ("lines", "a face was named", "that voice has no face yet", "its own face", "another, its own in view", "another, its own not in view")
    print(f"| of lines of a second or more | {SOFT} | {LOUD} |\n|---|---:|---:|")
    for row in rows:
        print(f"| {row} | {found[SOFT, row]} | {found[LOUD, row]} |")
    for band in (SOFT, LOUD):
        alone, of = found[band, "named by one second alone"], found[band, "named by one second alone"] + found[band, "named by two seconds of lips or more"]
        day_of.share(f"{band}: named by one second of lips alone, of those with a read", alone, of, 1 / 3 if band == SOFT else "", False)
        print(f"  - named, and no read of it lies in the line: {found[band, 'named, and no read of it here']}")
    share = {}
    for band in (SOFT, LOUD):
        right, of = found[band, rows[3]], sum(found[band, row] for row in rows[3:])
        share[band] = right / of if of >= 20 else None
        day_of.share(f"{band}: the named face is that voice's own", right, of, 0.9 if band == SOFT else "")
    if None in share.values():
        return print("- against each other: too few")
    print(f"- soft against loud: {share[SOFT]:.0%} and {share[LOUD]:.0%} · bar at most 10 fewer: " + ("held" if share[LOUD] - share[SOFT] <= 0.1 else "**missed**"))


def test():
    host, zero, rows, said = 5_000_000, 1_010_000, [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - 5_000) * 1000})], {}

    def line(n, voice, db, face, *there):
        at, name = zero + n * 5000, f"l-{n}"
        rows.append((at + 500, day_of.FACES, {"faces": [{"id": one, "ymin": 0.1, "ymax": 0.4, "yaw": 0.1} for one in there]}))
        rows.append((at + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": at * 1000 - host, "sound": {"for_ms": 2000, "over_room_db": db, "voice": voice}}))
        said[name] = ("face", face) if face else (None, None)
    for n in range(3):
        line(n, 1, 15, "f1", "f1", "f2")
        line(n + 3, 2, 15, "f2", "f1", "f2")
    line(6, 1, 5, "f1", "f1", "f2")
    line(7, 1, 5, "f2", "f1", "f2")
    line(8, 1, 5, "f2", "f2")
    line(9, 3, 5, "f2", "f2")
    line(10, None, 5, "f2", "f2")
    line(11, 1, 5, None, "f2")
    line(500, 1, 5, "f1", "f1")
    rows.append((zero + 9_000_000, day_of.WORLD, {"people": [{"track": "f1", "ids": ["f1"]}, {"track": "f2", "ids": ["f2"]}], "said": said}))
    found = read(sorted(rows, key=lambda row: row[0]))
    assert found.pop((SOFT, "named, and no read of it here")) == 6 == found.pop((LOUD, "named, and no read of it here"))
    assert dict(found) == {(LOUD, "lines"): 6, (LOUD, "a face was named"): 6, (LOUD, "its own face"): 6, (SOFT, "lines"): 7, (SOFT, "a face was named"): 6, (SOFT, "its own face"): 1,
                           (SOFT, "another, its own in view"): 1, (SOFT, "another, its own not in view"): 1, (SOFT, "that voice has no face yet"): 2}, found
    show(found)
    # Another sits down where the first was: the world goes on under one `track`, and says that the face is another. A line of the first's voice put on them is wrong, and not "its own".
    rows, said = rows[:1], {}
    for n in range(3):
        line(n, 1, 15, "f1", "f1")
    line(3, 1, 5, "f3", "f3")
    for faces, right in ((({"n": 1, "ids": ["f1"]}, {"n": 2, "ids": ["f3"]}), 0), (({"n": 1, "ids": ["f1"]}, {"n": 2, "ids": ["f3"], "was": [1]}), 1)):
        world = [(zero + 9_000_000 + n, day_of.WORLD, {"people": [{"track": "f1", "ids": ["f1", "f3"], "face": face}], "said": said}) for n, face in enumerate(faces)]
        assert read(sorted(rows + world, key=lambda row: row[0]))[SOFT, "its own face"] == right
    # The eyes began anew, and another face has the first one's passing id (Arena, 29 Dec). The number beside the line says whose it was, and the world as it stood then whose the looks were.
    rows = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - 5_000) * 1000})]
    for n in range(4):
        line(n, 1, 5 if n == 3 else 15, None, "f1")
        entry = {"ref": f"l-{n}", "heard": {"face": "f1", "seen_by": "face"}, "face": {"n": 2 if n == 3 else 1}}
        whole = {"people": [{"track": "f1", "ids": ["f1"], "face": {"n": 2 if n == 3 else 1, "ids": ["f1"]}}], "happened": {"entries": [entry]}}
        rows.append((zero + n * 5000 + 100, day_of.WORLD, {"people": whole["people"]}))
        rows.append((zero + n * 5000 + 2500, day_of.WORLD, {"people": whole["people"], "said": day_of.said_in(whole)}))
    found = read(sorted(rows, key=lambda row: row[0]))
    assert (found[SOFT, "its own face"], found[SOFT, "another, its own not in view"], found[LOUD, "its own face"]) == (0, 1, 3), found
    # A second of lips that lies half in one line and half in the next is neither's, as with the world.
    halves = day_of.Day([(1_000_000, day_of.ACT, {"at_us": (1_000_000 - 5_000) * 1000}), *((zero + at, day_of.LINE, {"line": f"l-{at}", "final": True, "words": "x", "start_us": (zero + at) * 1000 - host, "sound": {"for_ms": 2000, "over_room_db": 8}}) for at in (0, 2000)),
                         *((zero + 2600 + more, day_of.FACES, {"faces": [{"id": f"f{more}", "ymin": 0.1, "ymax": 0.4, "yaw": 0.1, "speaking": {"lips": {"fit": 1.0, "end_us": (zero + 2500) * 1000 - host + more}}}]}) for more in (-1, 0, 1))])
    assert [[face for (face, _), _ in halves.near_reads(line["from"], line["end"])] for line in halves.lines.values()] == [["f-1"], ["f1"]]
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
    show(read(sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])))


if __name__ == "__main__":
    main()
