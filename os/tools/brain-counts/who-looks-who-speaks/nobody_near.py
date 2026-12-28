#!/usr/bin/env python3
"""In three of four lines of the day among people the eyes had no near face (`three_models.py`: 884 of 1,193). So whatever the lips, the look or the face could tell, there was nothing to
tell it of. Why? Too far off, only a body, the lamp looking another way, or nobody in the picture for long?
From the bus's record; no model is asked, nothing is written down. It prints counts alone: no word, name, id, place or time of day.

    python3 -B nobody_near.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...        (humans/faces/tracked humans/bodies/tracked body/joint_states hearing/line call/verdict act/progress)
    python3 -B nobody_near.py --test

A *line* is one of a person's with words, a second long or more. A *near* face is a tenth of the picture tall. Each line with none falls under the first of these that holds:
 1. *the eyes didn't look:* no look at all in it
 2. *a face, but small*
 3. *a body and no face:* somebody whose shoulders both show, as the eyes themselves ask it (`Body::shows_somebody`)
 4. *a near face up to 30 s before, and the head has turned since*, by 15° or more at its foot: it looked away from them
 5. *a near face up to 30 s before, and the head has not turned*: they went, or turned their back
 6. *nobody for longer*
*Loud*: 12 dB or more over the room. It hints at somebody who is near, and proves nothing: a loud voice across the room is one too.
*Came after:* a near face within 10 s after its end. Then there was one to be seen.

**What follows from it,** said before any run. Of the loud lines, which are the ones that count:
- 2 and 3 together a quarter or more: the eyes can do more, and it is Look-up's
- 4 a quarter or more: it looks away from who talks, and that is for whoever turns it
- 6 half or more: no model of the eyes helps there, and the ears have to tell"""
import argparse
import base64
import bisect
import collections
import datetime
import gzip
import json
import sys

import three_models as day_of

BODIES, JOINTS = "humans/bodies/tracked", "body/joint_states"
BACK_MS, AFTER_MS, TURNED_RAD, LOUD_DB = 30_000, 10_000, 0.26, 12
WHY = ("the eyes didn't look", "a face, but small", "a body and no face", "a near face just before, and it has turned since", "a near face just before, and it has not turned", "nobody for longer")


def more(name):
    """(ms, topic, body) of what `three_models.messages` leaves out."""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                if BODIES not in text[:600] + text[-300:] and JOINTS not in text[:600] + text[-300:]:
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        one = {"at": one["header"]["at_unix_ms"], "t": one["header"]["topic"], "b": json.loads(base64.b64decode(one["payload_b64"]))}
                    if one.get("t") in (BODIES, JOINTS):
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    continue
        except EOFError:        # one still being written
            pass


def shows(body):
    points = body.get("keypoints") or []
    left, right = points[5:7] if len(points) > 6 else (None, None)
    return left is not None and min(left["score"], right["score"]) >= 0.3 and abs(left["x"] - right["x"]) >= 0.15


class Times:
    """What was said when, to be looked up by time."""

    def __init__(self, rows):
        self.rows = sorted(rows, key=lambda row: row[0])
        self.at = [at for at, _ in self.rows]

    def within(self, since, until):
        return self.rows[bisect.bisect_left(self.at, since):bisect.bisect_right(self.at, until)]

    def before(self, at):
        found = bisect.bisect_right(self.at, at)
        return self.rows[found - 1][1] if found else None


def read(rows):
    """(why, loud, for the lamp, came after) of each line with no near face; how many lines there were; whether bodies and joints were told at all."""
    rows = [row for row in rows if row[1] is not None]
    day = day_of.Day([row for row in rows if row[1] not in (BODIES, JOINTS)])
    if day.offset is None:
        sys.exit("no clock in common: what was in view as a line was said isn't known")
    faces = Times((at, max((one["ymax"] - one["ymin"] for one in body.get("faces") or []), default=0)) for at, topic, body in rows if topic == day_of.FACES)
    near = Times((at, tall) for at, tall in faces.rows if tall >= day_of.NEAR)
    bodies = Times((at, any(map(shows, body.get("bodies") or []))) for at, topic, body in rows if topic == BODIES)
    foot = Times((at, dict(zip(body["name"], body["position"]))["base_yaw"]) for at, topic, body in rows if topic == JOINTS and "base_yaw" in (body.get("name") or []))
    loud = {body["line"]: (body.get("sound") or {}).get("over_room_db") for _, topic, body in rows if topic == day_of.LINE and body.get("final")}
    found = []
    for name, line in day.lines.items():
        if line["near"]:
            continue
        begin, end = ((us + day.offset) / 1000 for us in (line["from"], line["end"]))
        looks, last = faces.within(begin, end), near.within(begin - BACK_MS, begin)
        if not looks:
            why = WHY[0]
        elif max(tall for _, tall in looks) > 0:
            why = WHY[1]
        elif any(there for _, there in bodies.within(begin, end)):
            why = WHY[2]
        elif last:
            then, now = foot.before(last[-1][0]), foot.before((begin + end) / 2)
            why = WHY[3] if then is not None and now is not None and abs(now - then) >= TURNED_RAD else WHY[4]
        else:
            why = WHY[5]
        db = loud.get(name)
        found.append((why, db is not None and db >= LOUD_DB, day.to_it.get(name) is True, bool(near.within(end, end + AFTER_MS))))
    return found, len(day.lines), len(bodies.rows), len(foot.rows)


def show(found, lines, bodies, foot):
    print(f"{lines} lines of a second or more, {len(found)} with no near face. Bodies told {bodies} times, joints {foot} times." + ("" if bodies and foot else " **One of them isn't in the record, so its row says nothing.**"))
    for name, those in (("all", found), ("loud", [one for one in found if one[1]]), ("taken for the lamp", [one for one in found if one[2]])):
        count, after = collections.Counter(one[0] for one in those), collections.Counter(one[0] for one in those if one[3])
        print(f"\n**{name}, {len(those)}**\n\n| | lines | of 100 | a near face came within 10 s after |\n|---|---:|---:|---:|")
        for why in WHY:
            print(f"| {why} | {count[why]} | {100 * count[why] / len(those) if those else 0:.0f} | {after[why]} |")


def test():
    host, zero = 5_000_000, 1_010_000
    rows = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})]

    def look(ms, tall):
        rows.append((zero + ms, day_of.FACES, {"faces": [] if tall is None else [{"id": "f1", "ymin": 0.1, "ymax": 0.1 + tall, "yaw": 0.1}]}))

    def line(name, ms, db, tall=None, looks=True):
        for more_ms in range(100, 2000, 300) if looks else ():
            look(ms + more_ms, tall)
        rows.append((zero + ms + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": (zero + ms) * 1000 - host, "sound": {"for_ms": 2000, "over_room_db": db}}))
        rows.append((zero + ms + 2100, day_of.VERDICT, {"line": name, "at_us": (zero + ms + 2100) * 1000 - host, "settled": True, "called": {"open": name == "l-2"}}))

    def yaw(ms, rad):
        rows.append((zero + ms, JOINTS, {"name": ["base_yaw"], "position": [rad]}))
    points = [{"x": 0.5, "y": 0.5, "score": 0.9}] * 5 + [{"x": 0.3, "y": 0.5, "score": 0.9}, {"x": 0.6, "y": 0.5, "score": 0.9}]
    yaw(0, 0.0)
    line("l-0", 0, 20, 0.3)                 # near: not counted
    line("l-1", 3000, 20)                   # a near face just before, not turned
    yaw(6000, 0.5)
    line("l-2", 7000, 5)                    # turned since
    line("l-3", 10_000, 12, 0.05)           # small
    line("l-4", 13_000, None)               # a body
    rows.append((zero + 14_000, BODIES, {"bodies": [{"score": 0.9, "keypoints": points}]}))
    line("l-5", 60_000, 15)                 # nobody for longer, and somebody comes
    look(65_000, 0.2)
    line("l-6", 200_000, 15, looks=False)   # no look
    found, lines, *_ = read(sorted(rows, key=lambda row: row[0]))
    assert (lines, found) == (7, [(WHY[4], True, False, False), (WHY[3], False, True, False), (WHY[1], True, False, False), (WHY[2], False, False, False), (WHY[5], True, False, True), (WHY[0], True, False, False)]), found
    show(found, lines, 1, 2)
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
    rows = [row for name in asked.files for part in (day_of.messages, more) for row in part(name) if row[1] is not None and since <= row[0] <= until]
    show(*read(sorted(rows, key=lambda row: row[0])))


if __name__ == "__main__":
    main()
