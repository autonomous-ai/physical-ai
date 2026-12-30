#!/usr/bin/env python3
"""Row 4 by a day's record, all of Look-up's counts in one print: the day is read once. No model is asked, nothing is written down, and counts alone are printed: no word, name, id, place or time of day.

    python3 -B evening.py --day 2026-12-29 --from 08:02 [--to 18:15] FILE...
    python3 -B evening.py --test

FILE as in `three_models.py`: `bus.jsonl` or `pai-bus record`, packed or not. Topics: humans/faces/tracked hearing/line call/verdict world/state act/progress attention/focus voice/state.

What each is for, on the 29th. **That day's build (`9f9ff6e4af`) doesn't read lips in soft lines yet: `eaf85abd8d` goes onto the lamp at 19:00, when people have gone.** So this is its second "before", and
its bars are held against the first day it runs among people:
 1. `why_unread`      were the lips read, by how loud: of lines under 12 dB with a face turned to it 7 of 10 (22 of 48 on the 28th)
 2. `face_and_voice`  is the named face the voice's own, soft and loud apart: 9 of 10, and at most 1 in 10 worse than loud. If one falls, the ear opens the reading no more
 3. `who_said_it`     what the world makes of it, and at which step it gives up
 4. `callers`         who called it: in the picture or not (21 of 27 calls by name on the 28th: not)
 5. `three_models`    lips, gaze and voice against each other
Left out, as they had their answer on the 28th: `whose_line`, `nobody_near`, `where_it_points`."""
import argparse
import datetime
import sys
import traceback

import callers
import face_and_voice
import three_models
import who_said_it
import why_unread

COUNTS = (("why_unread: were the lips read, by how loud", lambda rows: why_unread.show(*why_unread.read(rows))),
          ("face_and_voice: is it the voice's own face", lambda rows: face_and_voice.show(face_and_voice.read(rows))),
          ("who_said_it: what the world makes of it", lambda rows: who_said_it.show(*who_said_it.read(rows))),
          ("callers: who called it, in the picture or not", lambda rows: callers.show(callers.read(rows))),
          ("three_models: lips, gaze and voice against each other", lambda rows: three_models.show(three_models.Day(rows))))


def every(rows):
    """Each count, whatever happens to another. Whether all of them ran."""
    fell = []
    for name, count in COUNTS:
        print(f"\n# {name}\n", flush=True)
        try:
            count(rows)
        except (Exception, SystemExit) as why:     # one that falls must not take the others along
            fell.append(name.split(":")[0])
            print(f"**fell: {type(why).__name__}: {str(why)[:200]}** at line {traceback.extract_tb(why.__traceback__)[-1].lineno}")
    print("\nall five ran" if not fell else "\n**fell: " + ", ".join(fell) + "**")
    return not fell


def test():
    day = three_models
    host, zero = 5_000_000, 1_010_000
    rows = [(1_000_000, day.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})]
    for n in range(30):
        at, name = zero + n * 5000, f"l-{n}"
        for ms in (200, 700, 1200, 1700):
            rows.append((at + ms, day.FACES, {"faces": [{"id": "f1", "ymin": 0.1, "ymax": 0.4, "yaw": 0.1, "pitch": 0.0, "looking": True, "facing": True,
                                                          "speaking": {"state": "yes", "score": 1, "lips": {"fit": 1.0, "end_us": (at + 1000) * 1000 - host}}}]}))
        rows.append((at + 2000, day.LINE, {"line": name, "final": True, "words": "Lamp, hi", "start_us": at * 1000 - host, "sound": {"for_ms": 2000, "over_room_db": 8 + n % 8, "voice": 1}}))
        rows.append((at + 2100, day.VERDICT, {"line": name, "at_us": (at + 2100) * 1000 - host, "settled": True, "called": {"open": True, "why": "name"}, "kind": "start"}))
        rows.append((at + 2200, day.WORLD, {"people": [{"track": "f1", "ids": ["f1"]}], "said": {name: ("face", "f1")}}))
    rows.sort(key=lambda row: row[0])
    counted = why_unread.read(rows)[0]
    # A stop can be heard before any line has begun: its verdict names none, and all five fell for it (30 Dec, the hour before the day).
    for n in (0, 7, 29):
        at = zero + n * 5000 + 2150
        rows.append((at, day.VERDICT, {"at_us": at * 1000 - host, "settled": True, "called": {"open": n == 7, **({"why": "name"} if n == 7 else {})}, "kind": "stop"}))
    rows.sort(key=lambda row: row[0])
    assert every(rows) and why_unread.read(rows)[0] == counted
    # The lamp begins anew: its clock, its lines' times and its numbers begin at nothing. Both pieces read as two whole ones.
    later = [(at + 900_000, topic, three_models.moved(topic, body, -900_000_000 - 1_000_000_000, 0) if topic != day.WORLD else body) for at, topic, body in rows]
    later = [(at, topic, {**body, "at_us": body["at_us"] + 900_000_000} if body.get("at_us") else {**body, "start_us": body["start_us"] + 900_000_000, "line": "b" + body["line"]} if topic == day.LINE else body)
             for at, topic, body in later]
    for _, topic, body in later:
        for one in body.get("faces") or [] if topic == day.FACES else []:
            one["speaking"]["lips"]["end_us"] += 900_000_000
    both, pieces = three_models.one_clock(sorted([*rows, *later], key=lambda row: row[0]))
    found = why_unread.read(both)[0]
    assert pieces == 2 and sum(n for (_, _, read), n in found.items() if read) == 60 and not sum(n for (_, _, read), n in found.items() if not read), (pieces, found)
    assert three_models.one_clock(rows) == (rows, 1)
    # And one that falls is said, and the others run.
    assert not every([(1, day.LINE, {})])
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since or not asked.day:
        ask.error("--day, --from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=three_models.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    rows, unread = [], 0
    for name in asked.files:
        for row in three_models.messages(name):
            unread += row[1] is None
            if row[1] is not None and since <= row[0] <= until:
                rows.append(row)
    rows, pieces = three_models.one_clock(sorted(rows, key=lambda row: row[0]))
    print(f"{len(rows)} messages, {unread} not read; the lamp began {pieces - 1} times anew in them")
    sys.exit(not every(rows))


if __name__ == "__main__":
    main()
