#!/usr/bin/env python3
"""Since when is somebody's face turned to the lamp, as a person would say it? By today's fact it turned anew 205 times in 38 minutes at a quiet desk, and nearly each thought was told "for 2 s now" (tests-9674, 8301291504 on #13470). Which look is one "in which they were really turned away" (the PM, 8301313541)?

    python3 -B -I turned_since.py [--from HH:MM] [--to HH:MM] RECORD...        a minute or less for an hour of record
    python3 -B -I turned_since.py --test

RECORD: a lamp's record with `humans/faces/tracked`, plain, gz or xz, a row `{"t", "at", "b"}` or as `pai-bus record` has it. No model. It prints counts and seconds: no clock time, no id, no place.

**Today a face is turned to the lamp by its eyes where they could be read (`looking`), else by its head (`facing`)** (`Face::turned_to_lamp`). Somebody at a screen looks up and down with their head where it was. So these ways, each without a number of ours:
  `today`     turned away in any look in which that says no
  `head`      turned away only in a look in which the HEAD is turned away: eyes that go elsewhere are no turning away
  `head, held` the same, once it has been so for HELD_S, as `pai-world` has it of any reading of a face (`changes.rs`, HELD_US); so 0.624 is built
  `eyes, held` today's fact, held so: what `happened` tells the thinking as "turned to you" and "turned away"
  `in view`   never, as long as their face is found: how long they have been there
In each a look that can't tell, or without a face, ends nothing by itself; a face that is gone for GONE_S, as `pai-world` has it while nobody is here, does. It follows the tallest face of each look: for a desk with one person.

**What decides, written on 2 January before any run,** for the looks in which the face is turned to it today, as only these are told:
  a way is good if what it says is 60 s or more in at least half of these looks, and if it still ends: at least once an hour somebody is told as turned away
**Added on 2 January, 15:45, before its run:** of what the thinking is told as turns, `eyes, held` (Reviewer 1, 8302755215: 201 in 38 minutes, for somebody who hardly moves), `head, held` leaves at most a quarter. Then the turns may go by the head as well.
If `head` is good, it is taken. If it isn't, its turns stand in the second table: whether the head goes away for a moment or for long.
*It can't show* whether the head was read rightly, nor how it is with several people."""
import argparse
import base64
import datetime
import gzip
import json
import lzma
import os
import statistics
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPIC, GONE_S, LONG_S, HELD_S = "humans/faces/tracked", 2.0, 60, 0.5
WAYS = ("today", "head", "eyes, held", "head, held", "in view")
SPANS = (("under 1 s", 1), ("1 to 5 s", 5), ("5 to 60 s", 60), ("longer", float("inf")))


def opened(path):
    with open(path, "rb") as file:
        first = file.read(6)
    return (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open)(path, "rb")


def looks(path, since, until):
    """(seconds, what the eyes say, what the head says) of each look's tallest face; None for both with no face in it."""
    with opened(path) as rows:
        for row in rows:
            if b'"humans/faces/tracked"' not in row[:900]:
                continue
            try:
                one = json.loads(row)
                if "header" in one:
                    if one["header"].get("topic") != TOPIC:
                        continue
                    at, body = one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
                elif one.get("t") == TOPIC and isinstance(one.get("b"), dict):
                    at, body = one["at"], one["b"]
                else:
                    continue
            except (ValueError, KeyError):
                continue
            clock = datetime.datetime.fromtimestamp(at / 1_000, ZONE).strftime("%H:%M")
            if (since and clock < since) or (until and clock >= until):
                continue
            faces = body.get("faces") or []
            face = max(faces, key=lambda one: one["ymax"] - one["ymin"], default=None)
            yield at / 1_000, face is not None, face and face.get("looking"), face and face.get("facing")


def says(way, looking, facing):
    """Whether this look says that they are turned to it, turned away, or nothing."""
    if way in ("today", "eyes, held"):
        return facing if looking is None else looking
    # Eyes that meet the lamp are a face that is turned to it, however the head was read.
    return (True if looking else facing) if way in ("head", "head, held") else True


def follow(rows, way):
    """(for how long at each look that is turned to it today, how often it turned to it anew, each stretch turned away in seconds)."""
    told, anew, aways = [], 0, []
    since = away = seen = None
    holds, other = HELD_S if way.endswith("held") else 0, None
    for at, face, looking, facing in rows:
        if not face:
            continue
        if seen is not None and at - seen > GONE_S:
            since = away = other = None
        seen = at
        says_so = says(way, looking, facing)
        # A reading other than what stands counts only once it has held; of a face just found the first one stands at once.
        stands = None if since is None and away is None else since is not None
        if holds and says_so is not None and stands is not None:
            if says_so == stands:
                other = None
            else:
                other = at if other is None else other
                says_so = None if at - other < holds else says_so
        if says_so is False:
            since, away = None, at if away is None else away
        elif says_so and since is None:
            since, anew = at, anew + 1
            if away is not None:
                aways.append(at - away)
                away = None
        if since is not None and says("today", looking, facing):
            told.append(at - since)
    return told, anew, aways


def report(rows):
    rows = sorted(rows, key=lambda row: row[0])
    hours = sum(min(b[0] - a[0], 60) for a, b in zip(rows, rows[1:])) / 3_600
    faces = [row for row in rows if row[1]]
    if not faces or not hours:
        print("No face in it.")
        return {}
    share = lambda some: f"{100 * sum(some) / len(faces):.0f} of 100"  # noqa: E731
    print(f"{len(rows)} looks in {60 * hours:.0f} minutes, {len(faces)} with a face. Of these the eyes were read in {share(row[2] is not None for row in faces)}, the head in {share(row[3] is not None for row in faces)}; the eyes were elsewhere with the head its way in {share(row[2] is False and row[3] is True for row in faces)}.\n")
    print("| turned away by | it turned to it anew | an hour | told \"for\", middle | a quarter under | longest | 60 s and more | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    good, each = {}, {}
    for way in WAYS:
        told, anew, each[way] = follow(rows, way)
        if not told:
            continue
        told.sort()
        long = sum(one >= LONG_S for one in told) / len(told)
        good[way] = long >= 0.5 and anew / hours >= 1
        print(f"| {way} | {anew} | {anew / hours:.0f} | {statistics.median(told):.0f} s | {told[len(told) // 4]:.0f} s | {told[-1]:.0f} s | {100 * long:.0f} of 100 | {'good' if good[way] else '-'} |")
    print("\n| turned away for | " + " | ".join(name for name, _ in SPANS) + " |\n|---|" + "---:|" * len(SPANS))
    for way in WAYS[:4]:
        cells, least = [], 0
        for _, most in SPANS:
            cells.append(str(sum(least <= one < most for one in each[way])))
            least = most
        print(f"| {way} | " + " | ".join(cells) + " |")
    print(f"\n**{'HELD: head' if good.get('head') else 'MISSED'}**")
    eyes, head = (follow(rows, way)[1] for way in ("eyes, held", "head, held"))
    print(f"Turns told: {eyes} by the eyes, {head} by the head. **{'HELD' if eyes and 4 * head <= eyes else 'MISSED'}: at most a quarter**")
    return good


def test():
    def face(looking, facing, tall=0.3):
        return {"id": "f1", "xmin": 0.4, "xmax": 0.6, "ymin": 0.2, "ymax": 0.2 + tall, "looking": looking, "facing": facing}

    def record(says_at, seconds=3_600, other=None):
        for n in range(4 * seconds):
            its = says_at(n / 4)
            yield {"t": TOPIC, "at": 1_798_860_000_000 + 250 * n, "b": {"faces": ([face(*its)] if its else []) + ([other] if other else [])}}

    def run(rows, form="plain"):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "r")
            if form == "bus":
                rows = ({"header": {"topic": TOPIC, "at_unix_ms": row["at"]}, "payload_b64": base64.b64encode(json.dumps(row["b"]).encode()).decode()} for row in rows)
            with (lzma.open if form == "bus" else open)(path, "wt", encoding="utf-8") as out:
                out.writelines(json.dumps(row) + "\n" for row in rows)
            return list(looks(path, None, None))
    # The eyes go down to the keys every ten seconds; the head turns away for a minute each twenty.
    desk = run(record(lambda at: (None, False) if at % 1_200 < 60 else (at % 10 > 4, True)))
    good = report(desk)
    assert good == {"today": False, "head": True, "eyes, held": False, "head, held": True, "in view": True}, good
    assert run(record(lambda at: (at % 10 > 4, True), 60), "bus") == run(record(lambda at: (at % 10 > 4, True), 60)), "both kinds of record"
    told, anew, aways = follow(desk, "head")
    assert anew == 3 and max(told) > 1_100 and [round(one) for one in aways] == [60, 60, 60], (anew, max(told), aways)
    # The head itself goes to and fro.
    assert report(run(record(lambda at: (None, at % 10 > 4))))["head"] is False
    # It can't tell, or a look finds no face: neither is a turning away. Gone for longer is.
    assert follow(run(record(lambda at: (None, None) if at % 10 < 3 else None if at % 10 < 4 else (True, True), 60)), "head")[1] == 1
    assert follow(run(record(lambda at: None if at % 30 < 5 else (True, True), 60)), "head")[1] == 2
    # The eyes say so though the head was read as away.
    assert follow(run(record(lambda at: (True, False), 60)), "head")[1] == 1
    # One bad look in ten seconds is a turn of the head, and none once it has to hold.
    bad = run(record(lambda at: (None, at % 10 != 5), 600))
    assert follow(bad, "head")[1] == 61 and follow(bad, "head, held")[1] == 1, (follow(bad, "head")[1], follow(bad, "head, held")[1])
    turns = run(record(lambda at: (None, at % 60 > 10), 600))
    assert follow(turns, "head, held")[1] == follow(turns, "head")[1] == 10
    # The tallest face is followed.
    assert follow(run(record(lambda at: (True, True), 60, face(False, False, 0.1))), "head")[1] == 1
    assert report([]) == {}
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("records", nargs="*")
    given.add_argument("--from", dest="since")
    given.add_argument("--to", dest="until")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.records:
        sys.exit("which record?")
    return report([row for path in given.records for row in looks(path, given.since, given.until)]) and None


if __name__ == "__main__":
    main()
