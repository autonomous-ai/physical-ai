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
- *more than one fits* a third or more: the best of them has to be taken, or none: Look-up's

**Second table: at which step the world gives up** (`speaker.rs`, `by`, as of `c456126940`), of all lines with any face in view, a small one too. The lips are read of one or two near
faces alone, and by the world's rule one face in view without a read leaves the whole line untold. So a small face at the far wall may be all that is in the way.
- *a small face without a read* a third or more: that step is wrong, or the small face has to be told apart: World's and Look-up's together. Beside it: how many of these lines the near
  faces alone would settle, by the same bars."""
import argparse
import bisect
import collections
import datetime

import three_models as day_of

SAID_IT, AHEAD, DID_NOT = -0.75, 0.75, -1.75     # speaker.rs
STEPS = ("a face without a read, all such small", "a near face without a read, turned away", "a near face without a read, turned to it", "somebody in passing, not read", "one between yes and no",
         "one fits, another nearly as well", "told: a face", "told: nobody in view")
LIPS = ("none read, all turned away", "none read, though one was turned to it", "read, none fits", "one fits", "more than one fits")
WORLD = ("the face", "nobody in view", "it didn't look", "it can't tell", "not in the record")
WORDS = {"face": WORLD[0], "nobody_in_view": WORLD[1], "not_looked": WORLD[2]}


def judged(fits, passing):
    """What the world's bars make of the fits of those who were there."""
    best = sorted(fits, reverse=True)
    if best and best[0] >= SAID_IT:
        return STEPS[6] if all(best[0] - other >= AHEAD for other in best[1:]) else STEPS[5]
    if best and best[0] < DID_NOT:
        return STEPS[7] if all(fit is not None and fit < DID_NOT for fit in passing) else STEPS[3]
    return STEPS[4]


def steps(day, rows):
    """At which step each line with a face in view ends, and what the near faces alone would give."""
    looks = [(at, body.get("faces") or []) for at, topic, body in rows if topic == day_of.FACES]
    times = [at for at, _ in looks]
    found = collections.Counter()
    for line in day.lines.values():
        begin, end = ((us + day.offset) / 1000 for us in (line["from"], line["end"]))
        own = looks[bisect.bisect_left(times, begin):bisect.bisect_right(times, end)]
        there, tall, turned = collections.Counter(), collections.defaultdict(float), set()
        for _, faces in own:
            for face in faces:
                who = day.track.get(face["id"], face["id"])
                there[who] += 1
                tall[who] = max(tall[who], face["ymax"] - face["ymin"])
                if day_of.turned(face):
                    turned.add(who)
        if not there:
            continue
        fits = collections.defaultdict(dict)
        for (name, end_us), (fit, _) in day.near_reads(line["from"], line["end"]):
            if (min(line["end"], end_us) - max(line["from"], end_us - day_of.S)) * 2 > day_of.S:
                fits[day.track.get(name, name)].setdefault(end_us, fit)
        fit = {who: sum(all_.values()) / len(all_) for who, all_ in fits.items()}
        people = [who for who, count in there.items() if count * 2 >= len(own)]
        passing = [who for who in there if who not in people]
        unread = [who for who in people if who not in fit]
        near = [who for who in unread if tall[who] >= day_of.NEAR]
        if not people:
            step = STEPS[3]
        elif unread:
            step = STEPS[0] if not near else STEPS[2] if any(who in turned for who in near) else STEPS[1]
        else:
            step = judged([fit[who] for who in people], [fit.get(who) for who in passing])
        near_ones = [who for who in people if tall[who] >= day_of.NEAR]
        without = judged([fit[who] for who in near_ones], [fit.get(who) for who in passing if tall[who] >= day_of.NEAR]) if step == STEPS[0] and near_ones else "no near face" if step == STEPS[0] else ""
        found[step, without] += 1
    return found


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
    return found, same, steps(day, [row for row in rows if row[1] is not None])


def show(found, same, given_up):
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
    print(f"\n**At which step the world ends, {sum(given_up.values())} lines with any face in view**\n\n| | lines |\n|---|---:|")
    for step in STEPS:
        count = sum(n for (name, _), n in given_up.items() if name == step)
        print(f"| {step} | {count} ({count / max(1, sum(given_up.values())):.0%}) |")
    print("\nof those where only a small face had no read, by the near faces alone: " + ", ".join(f"{without} {n}" for (step, without), n in given_up.most_common() if step == STEPS[0]))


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
    for at, topic, body in [row for row in rows if row[1] == day_of.FACES and row[0] < zero + 2000]:
        rows.append((at + 30_000, topic, {"faces": [{**body["faces"][0], "speaking": {"state": "yes", "score": 1, "lips": {"fit": 1.0, "end_us": (zero + 31_000) * 1000 - host}}},
                                                    {"id": "f9", "ymin": 0.1, "ymax": 0.15}]}))
    rows.append((zero + 32_000, day_of.LINE, {"line": "l-7", "final": True, "words": "x", "start_us": (zero + 30_000) * 1000 - host, "sound": {"for_ms": 2000}}))
    rows.append((zero + 32_100, day_of.VERDICT, {"line": "l-7", "at_us": (zero + 32_100) * 1000 - host, "settled": True, "called": {"open": False}}))
    rows.append((zero + 40_000, day_of.WORLD, {"people": [{"track": "f1", "ids": ["f1"]}, {"track": "f2", "ids": ["f2"]}], "said": said}))
    found, same, given_up = read(sorted(rows, key=lambda row: row[0]))
    assert found == {(LIPS[3], WORLD[0], 2): 1, (LIPS[1], WORLD[3], 1): 1, (LIPS[0], WORLD[4], 1): 1, (LIPS[2], WORLD[1], 1): 1, (LIPS[4], WORLD[2], 2): 1, (LIPS[3], WORLD[4], 1): 1}, found
    assert same == [1, 1]
    assert given_up == {(STEPS[6], ""): 2, (STEPS[2], ""): 1, (STEPS[1], ""): 1, (STEPS[4], ""): 1, (STEPS[0], STEPS[6]): 1}, given_up
    show(found, same, given_up)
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
