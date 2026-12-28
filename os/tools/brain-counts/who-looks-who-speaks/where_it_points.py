#!/usr/bin/env python3
"""When somebody spoke and nobody near was in view, there had mostly been nobody for half a minute (`nobody_near.py`). Did the lamp look away from the place where people are, or are
they out of its sight there too? The place is where it saw near faces in this same time: at which turn of its foot.
From the bus's record; no model is asked, nothing is written down. It prints counts alone: no word, name, id, direction or time of day.

    python3 -B where_it_points.py --from 15:00 --to 16:00 [--day YYYY-MM-DD] FILE...        (as nobody_near.py; only where body/joint_states was recorded)
    python3 -B where_it_points.py --test

*A place where people are:* a sector of 10° of the foot's turn in which a near face was in view in one look of twenty or more. *It points there:* within 20° of the middle of such a
sector, a third of the picture or so. Only the foot is counted: how high it looks, and a head turned on its arm, are not.
A line is as in `nobody_near.py`; its turn is the one in the middle of it.

**What follows from it,** said before any run, of the lines with no near face, 20 or more of them:
- it points away from every such place in half or more: it looks the wrong way, and that is one cause for rows 4 and 6
- it points there in three of four or more: they are out of its sight or turned from it, and no turning helps
- between the two: both, and nothing is said of what weighs more
- it saw near faces nowhere often enough for a place: nothing is said (28 Dec, 15:00: 86 of 6,232 looks, and the print called that "the wrong way")
*What it can't see:* people who were never in view at all in that time have no place here. Lines of theirs count as "points there" or not by chance."""
import argparse
import bisect
import collections
import datetime
import math

import nobody_near
import three_models as day_of

SECTOR, WITHIN, OFTEN, LEAST = 10, 20, 0.05, 5


def read(rows):
    """(points there, how many near faces) of each line; and of all looks, with and without a near face, whether it pointed there."""
    rows = [row for row in rows if row[1] is not None]
    foot = nobody_near.Times((at, math.degrees(dict(zip(body["name"], body["position"]))["base_yaw"])) for at, topic, body in rows if topic == nobody_near.JOINTS and "base_yaw" in (body.get("name") or []))
    if not foot.rows:
        return None

    def turn(at):
        """The foot's turn at that time, none where nothing was told within a second of it."""
        found = bisect.bisect_right(foot.at, at)
        return foot.rows[found - 1][1] if found and at - foot.at[found - 1] <= 1000 else None
    day = day_of.Day([row for row in rows if row[1] not in (nobody_near.BODIES, nobody_near.JOINTS)])
    looks = [(turn(at), bool(near)) for at, near in day.looks]
    looks = [look for look in looks if look[0] is not None]
    every, near = collections.Counter(), collections.Counter()
    for where, there in looks:
        every[math.floor(where / SECTOR)] += 1
        near[math.floor(where / SECTOR)] += there
    places = [(sector + 0.5) * SECTOR for sector, count in near.items() if count >= LEAST and count >= OFTEN * every[sector]]

    def points(where):
        return any(abs(where - place) <= WITHIN for place in places)
    lines = []
    for name, line in day.lines.items():
        where = turn(((line["from"] + line["end"]) / 2 + day.offset) / 1000) if day.offset is not None else None
        if where is not None:
            lines.append((points(where), line["near"] > 0, day.to_it.get(name) is True))
    return lines, [(points(where), there) for where, there in looks], len(places), len(every)


def show(found):
    if found is None:
        return print("No joints in this record: nothing can be said.")
    lines, looks, places, sectors = found
    print(f"{len(looks)} looks and {len(lines)} lines with the joints known. It stood in {sectors} sectors of {SECTOR}°, near faces were seen in {places} of them.\n")
    away = [there for points, there in looks if not points]
    there = [there for points, there in looks if points]
    print(f"- of all looks it pointed where people are in {len(there)} of {len(looks)}; a near face was in view in {sum(there)} of those, and in {sum(away)} of the {len(away)} others")
    for name, those in (("lines with no near face", [one for one in lines if not one[1]]), ("lines with one", [one for one in lines if one[1]]), ("taken for the lamp, no near face", [one for one in lines if one[2] and not one[1]])):
        points = sum(one[0] for one in those)
        verdict = "" if name != "lines with no near face" else " · " + (
            "**no place where people are: nothing can be said**" if not places else "**too few**" if len(those) < 20 else "**it looks the wrong way**" if 2 * points <= len(those) else "**out of its sight there too**" if 4 * points >= 3 * len(those) else "**both**")
        print(f"- {name}: it pointed there in {points} of {len(those)}{verdict}")


def test():
    host, zero = 5_000_000, 1_010_000
    rows = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})]

    def part(at, degrees, near, name, called=False):
        for ms in range(0, 5000, 100):
            rows.append((zero + at + ms, nobody_near.JOINTS, {"name": ["base_yaw"], "position": [math.radians(degrees)]}))
        for ms in range(50, 5000, 250):
            rows.append((zero + at + ms, day_of.FACES, {"faces": [{"id": "f1", "ymin": 0.1, "ymax": 0.4, "yaw": 0.1}] if near else []}))
        rows.append((zero + at + 4000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": (zero + at + 1000) * 1000 - host, "sound": {"for_ms": 2000}}))
        rows.append((zero + at + 4100, day_of.VERDICT, {"line": name, "at_us": (zero + at + 4100) * 1000 - host, "settled": True, "called": {"open": called}}))
    part(0, -32, True, "l-1")
    part(5000, -32, False, "l-2")       # there, and nobody in view
    part(10_000, 60, False, "l-3", True)
    part(15_000, -14, False, "l-4")     # 21° beside the middle of it
    part(20_000, -16, False, "l-5")     # 19°
    found = read(sorted(rows, key=lambda row: row[0]))
    assert found[0] == [(True, True, False), (True, False, False), (False, False, True), (False, False, False), (True, False, False)], found[0]
    assert found[2:] == (1, 3) and read(rows[:1]) is None
    show(found)
    show((found[0] * 10, *found[1:]))
    show(([(False, False, False)] * 30, found[1], 0, 3))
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
    rows = [row for name in asked.files for part in (day_of.messages, nobody_near.more) for row in part(name) if row[1] is not None and since <= row[0] <= until]
    show(read(sorted(rows, key=lambda row: row[0])))


if __name__ == "__main__":
    main()
