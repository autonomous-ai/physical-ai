#!/usr/bin/env python3
"""Whose words are these: is the face the world tells the one who spoke? Two people sit in front of a real lamp and ask it twenty questions, in the order of the sheet, and whoever isn't asking keeps still (#13165, 8200768133).
From the bus's record; no model, nothing written. It prints clocks, sides and counts: no word, name or number of anybody.

    python3 -B right_face.py --sheet                  # the twenty questions, to print
    python3 -B right_face.py --day YYYY-MM-DD --from HH:MM:SS --to HH:MM:SS --sums-sit left|right FILE...
    python3 -B right_face.py --test

FILE and topics as in `lost_where.py`. `left` is the lamp's own left, as if you were the lamp and looked out at them: the left of its picture.
**Who spoke** is told by the question: one of the two asks only sums, the other only capitals, so nobody has to write down a clock for it, and a question that wasn't heard moves nothing (Light, 8201104067). A line with neither
in its words, or both, is shown and counts for nobody. **The order is mixed on purpose:** in two blocks a lamp that says "the same one as last time" is right in 18 of 20, and strictly by turns one that says "not the one of last time" in 19.
**Which lines:** those with words, begun in that time, and settled as said to the lamp. How many of the twenty they are is said first.
**Whose face it told** is known by where it was in the picture as the line was said: beside the other near face, on the left of it or on the right. The lamp may turn meanwhile; who sits left of whom stays.
- *right:* every face told for the line, while it was said and in the end, is the speaker's
- *the silent one:* the other's, at any time of it. Each is shown
- *can't be placed:* a face was told, and it never stood beside another one alone, or on both sides. It's not right, and is shown

**Bars, from before any run** (8200768133): right 9 of 10 of those told, of ten told at least. Beside it: right and told in time (less than half a second after it was settled whom the line was for, as in `lost_where.py`), 9 of 10 of all.
**"Held" stands only if nobody could have guessed it** (Stage, 8201339277): on the very lines a face was told for, a lamp that says always the same one, the one of last time, the other one, or the one before last must stay under the bar. A few questions
that weren't heard can spoil the order.
If nine of ten told are the silent one's, the sheet's sides are the likelier fault: no word on it, look by hand.

**What a stricter bar for the lips would cost** (Look-up, 8221907288 on #13196), below it: `whose_lips.py` has how often the lips of somebody who says nothing fit a loudspeaker's line, and here is what whoever did speak would lose. Of each line how
well the speaker's own lips fitted, the mean of its seconds, over how many, and the silent one's beside it. Then `speaker.rs`'s rule over these numbers at each bar and each least number of seconds: named are the lips that fit so well and by 0.75
better than the other's, and nobody where one of the two has no read. *It's reckoned, not what the world told; near faces alone; a third one in view isn't in it.*
**What follows, said before any run:** the speaker named ten times at least by today's rule, else no word. A stricter one that keeps nine of ten of those is worth a question to whoever owns `speaker.rs`; one that keeps fewer isn't. No more than
that: both turn to the lamp and speak up, and one keeps still, so elsewhere it costs more.
If the speaker's own lips have a read in fewer than half of the lines, the bar isn't what loses the names, and that is said instead."""
import argparse
import bisect
import collections
import datetime
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost_where
import surely_wrong
import three_models as day_of

SUM, CAPITAL = "sum", "capital"
SHEET = [(SUM, "three plus four"), (SUM, "ten plus five"), (CAPITAL, "Peru"), (CAPITAL, "Norway"), (CAPITAL, "Japan"), (SUM, "six plus two"), (CAPITAL, "Egypt"), (SUM, "eight plus nine"), (SUM, "twelve plus one"), (CAPITAL, "Italy"),
         (CAPITAL, "Kenya"), (SUM, "five plus five"), (SUM, "seven plus four"), (SUM, "two plus nine"), (CAPITAL, "Canada"), (SUM, "nine plus six"), (CAPITAL, "Spain"), (CAPITAL, "Greece"), (SUM, "four plus eight"), (CAPITAL, "Cuba")]
ASKS = {SUM: re.compile(r"\bplus\b|\+", re.I), CAPITAL: re.compile(r"\bcapital\b", re.I)}
SIDES = "no word on it: nearly each one is the other's, so look at the sheet's sides first"
GUESSED = "no word on it: on the lines that are left, guessing would do as well"
RIGHT, SILENT, NOWHERE, NOT_TOLD = "right", "the silent one", "can't be placed", "not told"
ENOUGH = 10
STRICTER = [(fit, seconds) for fit in (lost_where.SAID_IT, -0.25, 0.0, 0.5) for seconds in (1, 2, 3)]     # the first is `speaker.rs` as it is
UNREAD = "no word on it: the speaker's own lips were read in fewer than half of the lines"


def asked_by(words):
    """Which of the two asked this, by its words; None where they don't tell."""
    kinds = [kind for kind, has in ASKS.items() if has.search(words)]
    return kinds[0] if len(kinds) == 1 else None


def sides(day, looks):
    """{who: "left" or "right"} by the looks that show just two near faces. A face may get another number as the lamp turns, so there can be more names than two; one that stood on both sides is left out."""
    seen = {}
    for at, faces in looks:
        near = sorted((face for face in faces if face["ymax"] - face["ymin"] >= day_of.NEAR), key=lambda face: face["xmin"] + face["xmax"])
        if len(near) == 2:
            for face, side in zip(near, ("left", "right")):
                seen.setdefault(day.who(face["id"], at), set()).add(side)
    return {who: next(iter(on)) for who, on in seen.items() if len(on) == 1}


def judge(rows, told, times, sums_sit):
    """[(ms it began, the speaker's side, how, whether it was told in time, whether a face got another number, the speaker's lips, the silent one's)] of each line; the side is None where its words don't say who asked. `times`: from and to, in ms."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day = day_of.Day(rows)
    if day.offset is None:
        raise SystemExit("no clock in common: when a line was said isn't known")
    lines, settled, _ = lost_where.gather(rows)
    looks = [(at, body.get("faces") or []) for at, topic, body in rows if topic == day_of.FACES]
    stamps, entries, found, words_of = [at for at, _ in looks], {}, [], {}
    for at, topic, body in rows:
        if topic == day_of.LINE and body.get("final") and body.get("words"):
            words_of.setdefault(body["line"], []).append(body["words"])
        elif topic == day_of.WORLD:
            for name, how in (body.get("said") or {}).items():
                face = how[1] if how[0] == "face" else None
                if not entries.get(name) or entries[name][-1][1] != face:
                    entries.setdefault(name, []).append((at, face))
    other = {"left": "right", "right": "left"}
    for name, (start_us, ms, _) in lines.items():
        begin = (start_us + day.offset) / 1000
        if not times[0] <= begin < times[1] or not settled.get(name, (0, False))[1]:
            continue
        # Read a second time, a line may say it better: any reading that tells is enough, if none tells otherwise.
        kinds = {kind for kind in map(asked_by, words_of[name]) if kind}
        speaker = None if len(kinds) != 1 else sums_sit if SUM in kinds else other[sums_sit]
        own = looks[bisect.bisect_left(stamps, begin):bisect.bisect_right(stamps, begin + ms)]
        where = sides(day, own)
        words = [*told.get(name, ()), *entries.get(name, ())]
        faces = [day.who(face, at) for at, face in words if face]
        how = NOT_TOLD if not faces or not speaker else RIGHT if all(where.get(who) == speaker for who in faces) else SILENT if any(where.get(who) == other[speaker] for who in faces) else NOWHERE
        by = settled[name][0] + lost_where.LATE_MS - 1
        stood = [lost_where.stood_since(sorted(one), by) for one in (told.get(name, ()), entries.get(name, ()))]
        lips = [fitted(day, where, side, start_us, start_us + ms * 1000) if speaker else None for side in (speaker, other.get(speaker))]
        found.append((begin, speaker, how, any(at is not None for at in stood), len(where) > 2, *lips))
    return sorted(found, key=lambda one: one[0])


def fitted(day, where, side, start_us, end_us):
    """(how well the lips of whoever sat on that side fitted the line, over how many seconds), a second told under two numbers once; None without a read."""
    fits = {read_us: fit for (who, read_us), (fit, _) in day.near_reads(start_us, end_us) if where.get(who) == side and lost_where.tells(read_us, start_us, end_us)}
    return (sum(fits.values()) / len(fits), len(fits)) if fits else None


def named(own, silent, bar, seconds):
    """Whom `speaker.rs`'s rule would name at this bar: the speaker, the silent one, or nobody."""
    if not own or not silent:
        return None
    for who, one, two in ((RIGHT, own, silent), (SILENT, silent, own)):
        if one[0] >= bar and one[0] - two[0] >= lost_where.AHEAD and one[1] >= seconds:
            return who
    return None


def show_lips(found):
    """What each bar would name; returns the word and {(bar, seconds): (the speaker, the silent one)}."""
    say = lambda one: "not read" if not one else f"{one[0]:.1f} over {one[1]} s"
    print("\n| clock | the speaker's lips | the silent one's |\n|---|---:|---:|")
    for at, *_, own, silent in found:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, day_of.ZONE):%H:%M:%S} | {say(own)} | {say(silent)} |")
    of = {how: collections.Counter(named(own, silent, *how) for *_, own, silent in found) for how in STRICTER}
    now = of[STRICTER[0]][RIGHT]
    print(f"\n| fits from | and over | the speaker named, of {len(found)} | the silent one | nobody | keeps of today's {now} |\n|---:|---:|---:|---:|---:|---|")
    for (bar, seconds), who in of.items():
        print(f"| {bar} | {seconds} s | {who[RIGHT]} | {who[SILENT]} | {who[None]} | {'as it is' if (bar, seconds) == STRICTER[0] else '' if now < ENOUGH else 'nine of ten' if who[RIGHT] * 10 >= now * 9 else 'fewer'} |")
    keeps = [how for how in STRICTER[1:] if of[how][RIGHT] * 10 >= now * 9]
    word = (UNREAD if 2 * sum(own is not None for *_, own, _ in found) < len(found) else "too few named by today's rule" if now < ENOUGH else
            "worth a question: " + ", ".join(f"{bar} over {seconds} s" for bar, seconds in keeps) if keeps else "a stricter bar costs too many")
    print(f"\nwhat a stricter bar would cost: **{word}**")
    return word, {how: (who[RIGHT], who[SILENT]) for how, who in of.items()}


def guesses(speakers):
    """{a lamp that only guesses: how many of these lines it would have right}; where it has nothing to go by yet, it's lucky."""
    by = lambda back, same: sum(n < back or (speakers[n - back] == who) == same for n, who in enumerate(speakers))
    return {"always the same one": max(map(speakers.count, speakers), default=0), "the one of last time": by(1, True), "the other than last time": by(1, False), "the one before last": by(2, True)}


def show(found):
    print("| clock | who spoke sat | the face told | in time |\n|---|---|---|---|")
    for at, speaker, how, soon, *_ in found:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, day_of.ZONE):%H:%M:%S} | {speaker or 'not known by its words, counts for nobody'} | {'' if not speaker else how if how in (RIGHT, NOT_TOLD) else f'**{how}**'} | {'' if not speaker else 'yes' if soon else 'no'} |")
    found = [one for one in found if one[1]]
    hows = [one[2] for one in found]
    told, right, silent = len(hows) - hows.count(NOT_TOLD), hows.count(RIGHT), hows.count(SILENT)
    lucky = guesses([one[1] for one in found if one[2] != NOT_TOLD])
    word = "too few told" if told < ENOUGH else SIDES if silent * 10 >= told * 9 else GUESSED if right * 10 >= told * 9 and any(n * 10 >= told * 9 for n in lucky.values()) else "held" if right * 10 >= told * 9 else "missed"
    soon = sum(how == RIGHT and early for _, _, how, early, *_ in found)
    print(f"\nlines to the lamp, and it's known who asked: {len(found)} of the {len(SHEET)} on the sheet\nof {told} told a face: right {right}, the silent one {silent}, can't be placed {hows.count(NOWHERE)}. **{word}**\nbeside it, right and in time: {soon} of {len(found)}")
    print("a lamp that only guesses, on the same lines: " + ", ".join(f"{what} {n}" for what, n in lucky.items()))
    print(f"a face that got another number within the line: {sum(one[4] for one in found)} (more than two of twenty is a find of its own, the eyes')")
    return told, right, silent, word, soon


def test():
    zero, host = 1_000_000_000, 5_000_000
    assert [asked_by(words) for words in ("Hey Lamp, what's 3 + 4?", "what's three plus four", "the capital of Peru?", "a surplus", "the capital plus tax", "hm")] == [SUM, SUM, CAPITAL, None, None, None]
    who_asks = [1 if kind == SUM else 2 for kind, _ in SHEET]
    assert who_asks.count(1) == 10 and 8 <= sum(a == b for a, b in zip(who_asks, who_asks[1:])) <= 11, "neither the last one again nor the other one each time may pass"

    def play(names, late=(), gone=(), sums="left", again=None, cross=(), renumbered=(), unclear=(), lips=None):
        """The sheet, ten seconds a question. `names[n]`: whose face is told, 1 on the left, 2 on the right, 3 somebody else, None. `lips(n)`: the fits of the speaker's two seconds and of the silent one's; then what the bars make of them."""
        rows, told, said = [(zero - 100, day_of.ACT, {"at_us": (zero - 100) * 1000 - host})], {}, {}
        people = [{"track": f"t{who}", "face": {"n": who, "ids": [f"f{who}"]}} for who in (1, 2, 3, 4)]
        for n, (kind, _) in enumerate(SHEET):
            at, name, one = zero + n * 10_000, f"l{n}", names[n]
            turn = 0.1 * (n % 3)      # the lamp turns, and both move in its picture
            for off in range(0, 2000, 250):
                faces = [{"id": f"f{who}", "xmin": x + turn, "xmax": x + turn + .1, "ymin": .2, "ymax": .5} for who, x in ((1, .1), (2, .5)) if not (who == 2 and n in gone)]
                if n in cross and off > 1000:
                    faces[0]["xmin"], faces[0]["xmax"] = .9, 1.0
                if n in renumbered and off > 1000:
                    faces[0]["id"] = "f4"
                if lips:
                    for face in faces:
                        fits = lips(n)[(face["id"] in ("f1", "f4")) != (who_asks[n] == 1)]
                        if off // 1000 < len(fits):
                            face["speaking"] = {"lips": {"fit": fits[off // 1000], "end_us": (at + 1000 * (off // 1000 + 1)) * 1000 - host}}
                rows.append((at + off, day_of.FACES, {"faces": faces}))
            words = "x" if n in unclear else "what's 3 + 4" if kind == SUM else "the capital of Peru"
            rows.append((at + 2000, day_of.LINE, {"line": name, "final": True, "words": words, "start_us": at * 1000 - host, "sound": {"for_ms": 2000}}))
            rows.append((at + 2100, day_of.VERDICT, {"line": name, "at_us": (at + 2100) * 1000 - host, "settled": True, "called": {"open": True}}))
            if one:
                said[name] = ("face", f"face {one}")
                if again and n in again:
                    told[name] = [(at + 1500, f"f{again[n]}")]
            rows.append((at + (4000 if n in late else 2200), day_of.WORLD, {"people": people, "said": dict(said)}))
        found = judge(sorted(rows, key=lambda row: row[0]), told, (zero - 50, zero + 200_000), sums)
        return show_lips([one for one in found if one[1]]) if lips else show(found)
    but = lambda **other: [other.get(f"n{n}", who) for n, who in enumerate(who_asks)]
    wrong = lambda *at: [3 - who if n in at else who for n, who in enumerate(who_asks)]
    assert play(who_asks) == (20, 20, 0, "held", 20)
    assert play(wrong(3, 14)) == (20, 18, 2, "held", 18) and play(wrong(3, 14, 15))[:4] == (20, 17, 3, "missed")
    # A lamp that doesn't look at all, and three ways to guess (Light, 8201104067): the one of last time, the other one, always the same.
    for guess in ([1, *who_asks[:-1]], [1, *(3 - who for who in who_asks[:-1])], [1] * 20):
        assert play(guess)[3] == "missed"
    # The sheet's sides mixed up, also with two real mistakes beside it.
    assert play(who_asks, sums="right")[3] == SIDES and play(wrong(3, 14), sums="right")[3] == SIDES
    assert play([who if n % 3 == 0 else None for n, who in enumerate(who_asks)])[:4] == (7, 7, 0, "too few told")
    assert play(who_asks, late=(1, 2)) == (20, 20, 0, "held", 18)
    # First the silent one, while it was said, and the right one at the end: a program that went by the first was wrong.
    assert play(who_asks, again={5: 2})[:3] == (20, 19, 1)
    # A third one's face, one of the two out of the picture, or the two change places: not right, and nobody is blamed.
    assert play(but(n4=3))[:3] == (20, 19, 0) and play(who_asks, gone=(6,))[:3] == (20, 19, 0) and play(who_asks, cross=(7,))[:3] == (20, 19, 0)
    # Another number for one and the same face in the middle of a line, told by the one or by the other.
    assert play(who_asks, renumbered=(1, 7, 8))[:3] == (20, 20, 0) and play(but(n1=4, n7=4), renumbered=(1, 7, 8))[:3] == (20, 20, 0)
    assert max(guesses(who_asks).values()) < 18 and guesses([1] * 5 + [2] * 5)["the one of last time"] == 9
    # Only those lines told that go strictly by turns: all right, and it says nothing.
    turns = []
    for n, who in enumerate(who_asks):
        if not turns or who_asks[turns[-1]] != who:
            turns.append(n)
    assert len(turns) >= ENOUGH and play([who if n in turns else None for n, who in enumerate(who_asks)])[3] == GUESSED
    assert play(who_asks, unclear=(0, 9))[:4] == (18, 18, 0, "held")
    # The lips: all fit well; half of them just over today's bar; the silent one's fit instead; hers alone read; none read; a second told under two numbers is one.
    word, of = play(who_asks, lips=lambda n: ([2.0, 1.0], [-3.0, -3.0]))
    assert word.startswith("worth a question: -0.75 over 2 s") and "0.5 over 2 s" in word and "over 3 s" not in word and of[-0.75, 3] == (0, 0) and of[0.5, 2] == (20, 0), (word, of)
    word, of = play(who_asks, lips=lambda n: ([1.0, 0.0] if n % 2 else [-0.5, -0.7], [-3.0, -3.0]))
    assert (word, of[-0.75, 1], of[-0.25, 1], of[0.5, 1]) == ("worth a question: -0.75 over 2 s", (20, 0), (10, 0), (10, 0)), (word, of)
    word, of = play(who_asks, lips=lambda n: ([-1.0], [0.2]) if n < 3 else ([1.0], [0.5]) if n < 5 else ([1.0], [-2.0]))
    assert (word, of[-0.75, 1], of[0.5, 1], of[-0.75, 2]) == ("worth a question: -0.25 over 1 s, 0.0 over 1 s, 0.5 over 1 s", (15, 3), (15, 0), (0, 0)), (word, of)
    assert play(who_asks, lips=lambda n: ([1.0], []))[0] == "too few named by today's rule" and play(who_asks, lips=lambda n: ([], [1.0]))[0] == UNREAD
    assert play(who_asks, renumbered=(1, 7, 8), lips=lambda n: ([2.0, 1.0], [-3.0, -3.0]))[1][-0.75, 2] == (20, 0)
    # The sides told the wrong way round: the same lips are then the silent one's.
    assert play(who_asks, sums="right", lips=lambda n: ([2.0, 1.0], [-3.0, -3.0]))[1][-0.75, 1] == (0, 20)
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--sheet", action="store_true")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until")
    ask.add_argument("--sums-sit", choices=("left", "right"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if asked.sheet:
        print("| | who | |\n|---:|---|---|")
        for n, (kind, what) in enumerate(SHEET, 1):
            print(f"| {n} | {'sums' if kind == SUM else 'capitals'} | Hey Lamp, what's {what if kind == SUM else f'the capital of {what}'}? |")
        return None
    if not (asked.files and asked.since and asked.until and asked.sums_sit):
        ask.error("--from, --to, --sums-sit and at least one file")
    times = [datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M:%S").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until)]
    # A minute to either side: who is whom may be told before it, and the last words of a line after it.
    since, until = times[0] - 60_000, times[1] + 60_000
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    found = judge(rows, surely_wrong.faces_told(asked.files, since, until), times, asked.sums_sit)
    show(found)
    show_lips([one for one in found if one[1]])


if __name__ == "__main__":
    main()
