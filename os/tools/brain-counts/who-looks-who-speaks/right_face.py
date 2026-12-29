#!/usr/bin/env python3
"""Whose words are these: is the face the world tells the one who spoke? Two people sit in front of a real lamp, one asks ten questions while the other keeps still, then the other way round (#13165, 8200768133).
From the bus's record; no model, nothing written. It prints clocks, sides and counts: no word, name or number of anybody.

    python3 -B right_face.py --day YYYY-MM-DD --first HH:MM:SS --second HH:MM:SS --end HH:MM:SS --first-sits left|right FILE...
    python3 -B right_face.py --test

FILE and topics as in `lost_where.py`. `left` is the lamp's own left, as if you were the lamp and looked out at them: the left of its picture.
**Which lines:** those with words, begun in one of the two times, and settled as said to the lamp. How many of the twenty they are is said first.
**Whose face it told** is known by where it was in the picture as the line was said: beside the other near face, on the left of it or on the right. The lamp may turn meanwhile; who sits left of whom stays.
- *right:* every face told for the line, while it was said and in the end, is the speaker's
- *the silent one:* the other's, at any time of it. Each is shown
- *can't be placed:* a face was told, and the two weren't both in the picture in that line, or it's a third. It's not right, and is shown

**Bars, from before any run** (8200768133): right 9 of 10 of those told, of ten told at least. Beside it: told in time (less than half a second after it was settled whom the line was for, as in `lost_where.py`), 9 of 10 of all.
If every one told is the silent one's, the sheet's sides are the likelier fault: no word on it, look by hand."""
import argparse
import bisect
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost_where
import surely_wrong
import three_models as day_of

RIGHT, SILENT, NOWHERE, NOT_TOLD = "right", "the silent one", "can't be placed", "not told"
ENOUGH, ASKED = 10, 20


def sides(day, looks):
    """{who: "left" or "right"} of the two near faces of these looks, by the looks that show just two; empty where none does, or where they change places or are others."""
    seen = {}
    for at, faces in looks:
        near = sorted((face for face in faces if face["ymax"] - face["ymin"] >= day_of.NEAR), key=lambda face: face["xmin"] + face["xmax"])
        if len(near) == 2:
            for face, side in zip(near, ("left", "right")):
                seen.setdefault(day.who(face["id"], at), set()).add(side)
    return {who: next(iter(on)) for who, on in seen.items() if len(on) == 1} if len(seen) == 2 else {}


def judge(rows, told, times, first_sits):
    """[(ms it began, the speaker's side, how, whether it was told in time)] of each line. `times`: the three, in ms."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day = day_of.Day(rows)
    if day.offset is None:
        raise SystemExit("no clock in common: when a line was said isn't known")
    lines, settled, _ = lost_where.gather(rows)
    looks = [(at, body.get("faces") or []) for at, topic, body in rows if topic == day_of.FACES]
    stamps, entries, found = [at for at, _ in looks], {}, []
    for at, topic, body in rows:
        if topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                face = how[1] if how[0] == "face" else None
                if not entries.get(name) or entries[name][-1][1] != face:
                    entries.setdefault(name, []).append((at, face))
    first, second, end = times
    other = {"left": "right", "right": "left"}
    for name, (start_us, ms, _) in lines.items():
        begin = (start_us + day.offset) / 1000
        if not first <= begin < end or not settled.get(name, (0, False))[1]:
            continue
        speaker = first_sits if begin < second else other[first_sits]
        own = looks[bisect.bisect_left(stamps, begin):bisect.bisect_right(stamps, begin + ms)]
        where = sides(day, own)
        words = [*told.get(name, ()), *entries.get(name, ())]
        faces = [day.who(face, at) for at, face in words if face]
        how = NOT_TOLD if not faces else RIGHT if all(where.get(who) == speaker for who in faces) else SILENT if any(where.get(who) == other[speaker] for who in faces) else NOWHERE
        by = settled[name][0] + lost_where.LATE_MS - 1
        stood = [lost_where.stood_since(sorted(one), by) for one in (told.get(name, ()), entries.get(name, ()))]
        found.append((begin, speaker, how, any(at is not None for at in stood)))
    return sorted(found)


def show(found):
    print("| clock | who spoke sat | the face told | in time |\n|---|---|---|---|")
    for at, speaker, how, soon in found:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, day_of.ZONE):%H:%M:%S} | {speaker} | {how if how == RIGHT or how == NOT_TOLD else f'**{how}**'} | {'yes' if soon else 'no'} |")
    hows = [how for _, _, how, _ in found]
    named, right, silent = len(hows) - hows.count(NOT_TOLD), hows.count(RIGHT), hows.count(SILENT)
    word = "too few told" if named < ENOUGH else "no word on it: each one is the other's, so look at the sheet's sides first" if silent == named else "held" if right * 10 >= named * 9 else "missed"
    soon = sum(how == RIGHT and early for _, _, how, early in found)
    print(f"\nlines to the lamp: {len(found)} of the {ASKED} asked\nof {named} told a face: right {right}, the silent one {silent}, can't be placed {hows.count(NOWHERE)}. **{word}**\nbeside it, right and in time: {soon} of {len(found)}")
    return named, right, silent, word, soon


def test():
    zero, host = 1_000_000_000, 5_000_000
    think = {1: ("f1", "face 1"), 2: ("f2", "face 2"), 3: ("f3", "face 3")}

    def play(name_of, late=(), gone=(), first="left", again=None, cross=()):
        """Twenty lines, ten seconds apart. `name_of(n)`: 1, the one on the left; 2, on the right; 3, somebody else; None."""
        rows, told, said = [(zero - 100, day_of.ACT, {"at_us": (zero - 100) * 1000 - host})], {}, {}
        for n in range(20):
            at, name, one = zero + n * 10_000, f"l{n}", name_of(n)
            turn = 0.1 * (n % 3)      # the lamp turns, and both move in its picture
            for off in range(0, 2000, 250):
                faces = [{"id": f"f{who}", "xmin": x + turn, "xmax": x + turn + .1, "ymin": .2, "ymax": .5} for who, x in ((1, .1), (2, .5)) if not (who == 2 and n in gone)]
                if n in cross and off > 1000:
                    faces[0]["xmin"], faces[0]["xmax"] = .9, 1.0
                rows.append((at + off, day_of.FACES, {"faces": faces}))
            rows.append((at + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": at * 1000 - host, "sound": {"for_ms": 2000}}))
            rows.append((at + 2100, day_of.VERDICT, {"line": name, "at_us": (at + 2100) * 1000 - host, "settled": True, "called": {"open": True}}))
            if one:
                said[name] = ("face", think[one][1])
                if again and n in again:
                    told[name] = [(at + 1500, think[again[n]][0])]
            people = [{"track": f"t{who}", "face": {"n": who, "ids": [f"f{who}"]}} for who in (1, 2, 3)]
            rows.append((at + (4000 if n in late else 2200), day_of.WORLD, {"people": people, "said": dict(said)}))
        return show(judge(sorted(rows, key=lambda row: row[0]), told, (zero - 50, zero + 100_000 - 50, zero + 200_000), first))
    speaker = lambda n: 1 if n < 10 else 2
    assert play(speaker) == (20, 20, 0, "held", 20)
    assert play(speaker, first="right")[:4] == (20, 0, 20, "no word on it: each one is the other's, so look at the sheet's sides first")
    assert play(lambda n: 1) == (20, 10, 10, "missed", 10), "always the same one is right by half, and that's missed"
    assert play(lambda n: 3 - speaker(n) if n in (3, 14) else speaker(n)) == (20, 18, 2, "held", 18)
    assert play(lambda n: 3 - speaker(n) if n in (3, 14, 15) else speaker(n))[:4] == (20, 17, 3, "missed")
    assert play(lambda n: speaker(n) if n % 3 == 0 else None)[:4] == (7, 7, 0, "too few told")
    assert play(speaker, late=(1, 2)) == (20, 20, 0, "held", 18)
    # First the silent one, while it was said, and the right one at the end: a program that went by the first was wrong.
    assert play(speaker, again={5: 2})[:3] == (20, 19, 1)
    # A third one's face, one of the two out of the picture, or the two change places: not right, and nobody is blamed.
    assert play(lambda n: 3 if n == 4 else speaker(n))[:3] == (20, 19, 0) and play(speaker, gone=(6,))[:3] == (20, 19, 0) and play(speaker, cross=(7,))[:3] == (20, 19, 0)
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    for name in ("first", "second", "end"):
        ask.add_argument(f"--{name}")
    ask.add_argument("--first-sits", choices=("left", "right"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not (asked.files and asked.first and asked.second and asked.end and asked.first_sits):
        ask.error("--first, --second, --end, --first-sits and at least one file")
    times = [datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M:%S").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.first, asked.second, asked.end)]
    # A minute to either side: who is whom may be told before it, and the last words of a line after it.
    since, until = times[0] - 60_000, times[2] + 60_000
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    show(judge(rows, surely_wrong.faces_told(asked.files, since, until), times, asked.first_sits))


if __name__ == "__main__":
    main()
