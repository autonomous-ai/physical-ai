#!/usr/bin/env python3
"""136 of 310 lines had a near face whose lips were never read (`who_said_it.py`, 28 Dec). The lips are read only while the eyes' own detector (Silero) is sure of a voice, and that misses most
soft ones: 28 of 100 heard at 3 dB over the room (Hearing, 8157810318). Is it that, or the turned head?
From the bus's record; no model is asked, nothing is written down. It prints counts alone: no word, name, id, place or time of day.

    python3 -B why_unread.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B why_unread.py --test

Each line of a second or more with a near face in view: how many had any near face's lips read, by how loud the line was over the room and by whether a near face was turned to the lamp.

**What follows from it,** said before any run, 20 lines or more in what is held against each other:
- turned heads alike, read among the lines of 12 dB and more at least 30 of 100 oftener than among those under 9 dB: it's the detector that doesn't hear them, and the ear's own word on a
  line, which has them all, could open the reading: Look-up's and Hearing's
- loudness alike, read with a face turned at least 30 of 100 oftener than with none turned: it's the turned head, and nothing is mended
- both or neither: said as it is, and nothing built on it tonight

**Three near faces or more at some look of the line stand apart** (29 Dec, 12:15, set before the first evening with lips in soft lines). `pai-eyes` reads the lips while one or two are near and nobody's
otherwise (`asd::MOST_FACES`), so there neither the ear nor a turned head could change anything. On the 28th that was 18 of 310 lines, at the desk 34 of 112. The bar of the 30th, lips read in 7 of 10 soft lines
with a face turned to it, goes by the table, without them.

**And what could be said today and isn't:** of the lines whose speaker the world can't tell, in how many was the *nearest* face read, and its lips fit so badly that it didn't say this one
(under -1.75 on the mean, the world's own bar)? There "not the one before you" is known, though not who."""
import argparse
import collections
import datetime

import three_models as day_of
import who_said_it

LOUD = ((0, 6, "under 6 dB"), (6, 9, "6 to 8 dB"), (9, 12, "9 to 11 dB"), (12, 999, "12 dB and more"))
MOST_FACES, CROWD = 2, "three near faces or more"


def read(rows):
    rows = [row for row in rows if row[1] is not None]
    day = day_of.Day(rows)
    if day.offset is None:
        raise SystemExit("no clock in common: what was in view as a line was said isn't known")
    loud = {body["line"]: (body.get("sound") or {}).get("over_room_db") for _, topic, body in rows if topic == day_of.LINE and body.get("final") and body.get("sound")}
    found, untold, not_nearest = collections.Counter(), 0, 0
    for name, line in day.lines.items():
        if not line["near"] or loud.get(name) is None:
            continue
        band = CROWD if line["near"] > MOST_FACES else next(word for low, high, word in LOUD if low <= loud[name] < high)
        found[band, line["turned"], line["read"] > 0] += 1
        if (day.said.get(name) or ((None,),))[0][0] is not None:
            continue
        untold += 1
        looks = [faces for _, faces in day.looks_in(line["from"], line["end"]) if faces]
        nearest = collections.Counter(faces[0][0] for faces in looks).most_common(1)[0][0]     # `Day` has them tallest first
        fits = [fit for (face, end_us), (fit, _) in day.near_reads(line["from"], line["end"]) if face == nearest
                and (min(line["end"], end_us) - max(line["from"], end_us - day_of.S)) * 2 > day_of.S]
        not_nearest += bool(fits) and sum(fits) / len(fits) < who_said_it.DID_NOT
    return found, untold, not_nearest


def show(found, untold, not_nearest):
    def share(bands, turned):
        read_, all_ = (sum(n for (band, to, was), n in found.items() if band in bands and to in turned and (was or not only)) for only in (True, False))
        return read_, all_
    print("| how loud | a near face turned to it: read | all turned away: read | together |\n|---|---:|---:|---:|")
    for _, _, band in LOUD:
        print(f"| {band} | " + " | ".join("{} of {}".format(*share((band,), turned)) for turned in ((True,), (False,), (True, False))) + " |")
    words = [word for *_, word in LOUD]
    print("| together | " + " | ".join("{} of {}".format(*share(words, turned)) for turned in ((True,), (False,), (True, False))) + " |\n")

    def held(name, one, two):
        if min(one[1], two[1]) < 20:
            return print(f"- {name}: {one[0]} of {one[1]} against {two[0]} of {two[1]}, **too few**")
        more = one[0] / one[1] - two[0] / two[1]
        print(f"- {name}: {one[0]} of {one[1]} against {two[0]} of {two[1]}, {more:+.0%}: " + ("**yes**" if more >= 0.3 else "no"))
    for turned, name in (((True,), "turned to it"), ((False,), "turned away")):
        held(f"loud against soft, {name}", share(words[3:], turned), share(words[:2], turned))
    held("turned against not, 12 dB and more", share(words[3:], (True,)), share(words[3:], (False,)))
    held("turned against not, under 12 dB", share(words[:3], (True,)), share(words[:3], (False,)))
    soft = share(words[:3], (True,))
    day_of.share("under 12 dB, a face turned to it, one or two near: lips read", *soft, 0.7)
    (turned, of_turned), (away, of_away) = share((CROWD,), (True,)), share((CROWD,), (False,))
    print(f"- **{CROWD}, in none of the rows above: read {turned + away} of {of_turned + of_away}**, with one turned to it {turned} of {of_turned}")
    print(f"\nof {untold} lines whose speaker the world can't tell, the nearest face was read and didn't say it: {not_nearest}")


def test():
    host, zero = 5_000_000, 1_010_000
    rows, said = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})], {}

    def line(at, name, db, yaw, fit, word=(None, None)):
        for ms in range(50, 2000, 250):
            rows.append((zero + at + ms, day_of.FACES, {"faces": [{"id": "f1", "ymin": 0.1, "ymax": 0.4, "yaw": yaw, "speaking": {"state": "no", "score": 0, **(
                {} if fit is None else {"lips": {"fit": fit, "end_us": (zero + at + 1500) * 1000 - host}})}}, {"id": "f2", "ymin": 0.1, "ymax": 0.25, "yaw": 1.2}]}))
        rows.append((zero + at + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": (zero + at) * 1000 - host, "sound": {"for_ms": 2000, "over_room_db": db}}))
        rows.append((zero + at + 2100, day_of.VERDICT, {"line": name, "at_us": (zero + at + 2100) * 1000 - host, "settled": True, "called": {"open": False}}))
        said[name] = word
    line(0, "l-1", 15, 0.1, -2.5)
    line(5000, "l-2", 7, 0.1, None)
    line(10_000, "l-3", 15, 0.9, 1.0, ("face", "f1"))
    line(15_000, "l-4", 3, 0.9, -1.0)
    rows.append((zero + 40_000, day_of.WORLD, {"people": [{"track": "f1", "ids": ["f1"]}, {"track": "f2", "ids": ["f2"]}], "said": said}))
    found = read(sorted(rows, key=lambda row: row[0]))
    assert found == ({("12 dB and more", True, True): 1, ("6 to 8 dB", True, False): 1, ("12 dB and more", False, True): 1, ("under 6 dB", False, True): 1}, 3, 1), found
    show(*found)
    # A third comes near: nobody's lips are read, and the soft line stands in no row of the table.
    crowd = [(at, topic, {"faces": [*body["faces"], {"id": "f3", "ymin": 0.1, "ymax": 0.3, "yaw": 1.0}]} if topic == day_of.FACES and zero + 5000 <= at < zero + 7000 else body) for at, topic, body in rows]
    assert read(sorted(crowd, key=lambda row: row[0]))[0] == {("12 dB and more", True, True): 1, (CROWD, True, False): 1, ("12 dB and more", False, True): 1, ("under 6 dB", False, True): 1}
    show({("12 dB and more", True, True): 30, ("under 6 dB", True, False): 30, ("12 dB and more", False, True): 9, ("12 dB and more", False, False): 30}, 3, 1)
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
