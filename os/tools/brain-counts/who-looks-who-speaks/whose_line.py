#!/usr/bin/env python3
"""Whom was a line for? From its words nobody can tell "Are you done?" to a colleague from the same to the lamp (hear-m2, Builder 4, the PM's 8153762737). So for each
line of a day: how did the judge settle it, and what else was known as it ended? The faces, the lips, the voice, and what had been said just before.
From the bus's record, by `three_models.py`'s reading of it. No model is asked and nothing is written down. It prints counts alone: no word, name, id, place or time of day.

    python3 -B whose_line.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B whose_line.py --test

**The judge is no truth.** Nobody wrote down whom a line was for, so this shows what goes along with a yes or a no of the judge's, and where there is nothing to go by. Where a sign
stands against the judge, somebody has to listen or ask before either is called wrong. **And it is told some of these signs itself** (what was said before, who is in view): what goes along
with its yes may be the reason for it and no proof that it was right.

*Called*: by its name, a hand, the keys, or a stop. *Without a name*: it took the line by its words, or as it had just spoken.

A line is one of a person's with words, a second long or more, that was settled. What is known *as it ended*: looks and lips that had come by half a second after it, and
the voice's number as the line was first told, not as it was put right later.
- faces: a near one (a tenth of the picture tall) *turned to it* in half of the line's looks or more; near, but turned away; none near
- lips: the one face whose lips fit, turned to it or away; or nobody could be told
- voice: the number of the last line that was for the lamp, or another number; or it has none
- before: what had ended last, within ten seconds of its beginning: the lamp's own voice, a line for the lamp, a line for somebody else; or nothing
- long, loud (Builder 4's wish): how long they spoke, and how far over the room's quiet

**What it has to show to be worth building on,** set before any run: a sign, or two together, that stands beside 20 lines or more taken without a call by name or let go as a
person's, and is with one side four times as often as with the other. Whatever doesn't is of no use to the judge, however good it sounds."""
import argparse
import collections
import datetime
import sys

import three_models as day_of

SECONDS = 10_000_000
SIDES = ("called", "without a name", "for a person", "for nobody it knows")
SIGNS = ("faces", "lips", "voice", "before", "long", "loud")


def side_of(body):
    called = body.get("called") or {}
    if called.get("open") and called.get("why") in ("window", "for_me") and not body.get("name_confirmed"):
        return SIDES[1]
    if called.get("open") or body.get("kind") in ("stop", "pause"):
        return SIDES[0]
    return SIDES[2] if body.get("said_to") in ("person", "phone") else SIDES[3]


def read(rows):
    """Each settled line, oldest first: its side and its signs."""
    rows = [row for row in rows if row[1] is not None]
    day = day_of.Day(rows)
    side, voice, loud = {}, {}, {}
    for _, topic, body in rows:
        if topic == day_of.VERDICT and body.get("settled") and body.get("line"):
            side[body["line"]] = side_of(body)
        elif topic == day_of.LINE and body.get("final") and body.get("words") and body.get("sound"):
            voice.setdefault(body["line"], body["sound"].get("voice"))
            loud.setdefault(body["line"], body["sound"].get("over_room_db"))
    if day.offset is None:
        sys.exit("no clock in common: what was in view as a line was said isn't known")
    own = [(a * 1000 - day.offset, b * 1000 - day.offset) for a, b in day.sounded]
    lines = sorted(((name, line) for name, line in day.lines.items() if name in side), key=lambda one: one[1]["from"])
    found, its_voice, said = [], None, []
    for name, line in lines:
        begin, end = line["from"], line["end"]
        looks = [faces for _, faces in day.looks_in(begin, end)]
        turned = sum(any(face[1] for face in faces) for faces in looks)
        near = any(looks)
        fits = collections.defaultdict(list)
        for (face, _), (fit, at) in day.near_reads(begin, end):
            if at * 1000 - day.offset <= end + 500_000:
                fits[face].append(fit)
        fits = [face for face, all_ in fits.items() if sorted(all_)[len(all_) // 2] > 0]
        by = [face for faces in looks for face in faces if len(fits) == 1 and face[0] == fits[0]]
        number = voice.get(name)
        before = [(until, "it had just spoken") for since, until in own if since <= begin and begin - SECONDS <= until]
        before += [(until, what) for until, what in said if begin - SECONDS <= until <= begin + 500_000]
        signs = {
            "faces": "none near" if not near else "turned to it" if 2 * turned >= len(looks) else "near, turned away",
            "lips": "can't be told" if not by else "the speaker is turned to it" if 2 * sum(face[1] for face in by) >= len(by) else "the speaker is turned away",
            "voice": "no number" if number is None else "no line for it yet" if its_voice is None else "the last one's who spoke to it" if number == its_voice else "another's",
            "before": max(before)[1] if before else "nothing for ten seconds",
            "long": "1 to 2 s" if line["ms"] < 2000 else "2 to 3 s" if line["ms"] < 3000 else "3 s and more",
            "loud": "not known" if loud.get(name) is None else "under 6 dB" if loud[name] < 6 else "6 to 11 dB" if loud[name] < 12 else "12 dB and more",
        }
        found.append((side[name], signs))
        ours = side[name] in SIDES[:2]
        said.append((end, "a line for it" if ours else "a line for somebody else"))
        if ours and number is not None:
            its_voice = number
    return found


def table(found, signs):
    rows = collections.defaultdict(collections.Counter)
    for side, its in found:
        rows[" · ".join(its[sign] for sign in signs)][side] += 1
    sums = collections.Counter(side for side, _ in found)
    print(f"| {' · '.join(signs)} | " + " | ".join(SIDES) + " | |\n|---|" + "---:|" * len(SIDES) + "---|")
    for what, of in sorted(rows.items(), key=lambda row: -sum(row[1].values())):
        taken, theirs = of[SIDES[1]], of[SIDES[2]]
        note = ""
        if taken + theirs >= 20:
            # How often each side has it, one added to both so that none divides by nothing.
            more = ((taken + 1) / (sums[SIDES[1]] + 1)) / ((theirs + 1) / (sums[SIDES[2]] + 1))
            note = "**says something:** " + (f"for it, {more:.1f} times" if more >= 4 else f"for a person, {1 / more:.1f} times") if more >= 4 or more <= 0.25 else f"{more:.1f}"
        elif len(signs) > 1 and sum(of.values()) < 5:
            continue
        print(f"| {what} | " + " | ".join(str(of[side]) for side in SIDES) + f" | {note} |")
    print()


def show(found):
    sums = collections.Counter(side for side, _ in found)
    print(f"{len(found)} settled lines of a second or more: " + ", ".join(f"{side} {sums[side]}" for side in SIDES) + ".\n")
    silent = {"faces": "none near", "lips": "can't be told", "voice": "no number"}
    for side in SIDES:
        those = [its for one, its in found if one == side]
        if those:
            print(f"- {side}: nothing from faces, lips or voice in {sum(all(its[sign] == no for sign, no in silent.items()) for its in those)} of {len(those)}")
    print("\nThe last column: how many times as often a line taken *without a name* has it as one *for a person*. Empty: fewer than 20 of the two.\n")
    for sign in SIGNS:
        table(found, (sign,))
    print("Two together, five lines or more:\n")
    for at, one in enumerate(SIGNS):
        for two in SIGNS[at + 1:]:
            table(found, (one, two))


def test():
    host, zero = 5_000_000, 1_010_000
    rows = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})]

    def us(ms):
        return (zero + ms) * 1000 - host

    def line(at, name, voice, verdict, *faces):
        for ms in range(0, 2000, 250):
            rows.append((zero + at + ms + 100, day_of.FACES, {"faces": [
                {"id": who, "ymin": 0.1, "ymax": 0.4, "yaw": yaw, "facing": True, "speaking": {"state": "yes", "score": 1, "lips": {"fit": fit, "end_us": us(at + 1000)}}} for who, yaw, fit in faces]}))
        rows.append((zero + at + 2000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": us(at), "sound": {"for_ms": 2000, "voice": voice, "over_room_db": voice}}))
        rows.append((zero + at + 2100, day_of.VERDICT, {"line": name, "at_us": us(at + 2100), "settled": True, **verdict}))
    line(0, "l-1", 7, {"called": {"open": True, "why": "name"}}, ("f1", 0.1, 1.0), ("f2", 0.1, -1.0))
    rows += [(zero + 3000, day_of.VOICE, {"state": "speaking"}), (zero + 4000, day_of.VOICE, {"state": "resting"})]
    line(5000, "l-2", 7, {"called": {"open": True, "why": "for_me"}}, ("f1", 0.9, 1.0), ("f2", 0.1, -1.0))
    line(8000, "l-3", 9, {"called": {"open": False}, "said_to": "person"}, ("f2", 0.9, 1.0))
    line(30_000, "l-4", None, {"called": {"open": False}, "said_to": "radio"})
    # Said again later with another number: as the line ended nobody knew that.
    rows.append((zero + 33_000, day_of.LINE, {"line": "l-5", "final": False, "start_us": us(32_900), "voices": [{"of": "l-3", "voice": 7}]}))
    found = read(sorted(rows, key=lambda row: row[0]))
    assert found == [
        ("called", {"faces": "turned to it", "lips": "the speaker is turned to it", "voice": "no line for it yet", "before": "nothing for ten seconds", "long": "2 to 3 s", "loud": "6 to 11 dB"}),
        ("without a name", {"faces": "turned to it", "lips": "the speaker is turned away", "voice": "the last one's who spoke to it", "before": "it had just spoken", "long": "2 to 3 s", "loud": "6 to 11 dB"}),
        ("for a person", {"faces": "near, turned away", "lips": "the speaker is turned away", "voice": "another's", "before": "a line for it", "long": "2 to 3 s", "loud": "6 to 11 dB"}),
        ("for nobody it knows", {"faces": "none near", "lips": "can't be told", "voice": "no number", "before": "nothing for ten seconds", "long": "2 to 3 s", "loud": "not known"}),
    ], found
    one = {"faces": "turned to it", "lips": "can't be told", "voice": "no number", "before": "a line for it", "long": "1 to 2 s", "loud": "under 6 dB"}
    show(found + [("without a name", one)] * 30 + [("for a person", {**one, "faces": "none near"})] * 30)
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
    rows = [row for name in asked.files for row in day_of.messages(name) if row[1] is None or since <= row[0] <= until]
    print(f"{sum(row[1] is None for row in rows)} messages not read. ", end="")
    show(read(sorted(rows, key=lambda row: row[0])))


if __name__ == "__main__":
    main()
