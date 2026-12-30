#!/usr/bin/env python3
"""A loudspeaker says a list's lines, and the world gives 41 of 130 of them to whoever sits in the lamp's sight (print 4137, 30 Dec, #13196). By `speaker.rs` one sign alone names a face, that its lips fit the
sound over the line's seconds; that somebody looks at the lamp, or that nobody else is there, names nobody. So why did the lips fit? From the bus's record; no model, nothing written, counts alone.

    python3 -B whose_lips.py --day YYYY-MM-DD --from HH:MM [--to HH:MM] --played FOLDER [--played FOLDER ...] FILE...
    python3 -B whose_lips.py --test

FILE, `--played` and which lines count: as in `surely_wrong.py`, whose numbers stand above the tables, so that both are of the same lines. Of the lines played with a face in view, those with a face beside them at the end are wrong:
- **by how loud** the line was over the room, under 12 dB or not. Since 29 Dec the lips are read in soft lines as well, for as long as the ear has a line open (`ears_line.rs`, `b7131dd76f`, `13d77a5690`, `eaf85abd8d`)
- **by how many seconds** of the named face's lips told it
- **by how well they fit**, the mean over those seconds: just over the bar of `speaker.rs`, -0.75, up to 0, or over 0

Beside the last two stands how many lines with a face in view had so much (since 14:45): of a line that went to nobody, by the face whose lips fit it best. Only that says whether one second is wrong oftener than three.

**What follows, said before any run:**
 1. *Soft lines.* Twenty at least on either side, and the share of wrong ones under 12 dB more than 10 of 100 above that from 12 dB up: those three commits come out on the test lamp as well, the same day, and nobody waits for the two
    people. No more than that: they aren't what makes it
 2. *One second.* Half of the wrong ones or more told by one second alone: that is what to ask about, how many seconds a name needs, and it is `pai-world`'s
 3. *How well.* Half or more between -0.75 and 0: the bar lets them through, `pai-world`'s. Else the lips fit in earnest, and either somebody spoke along or the model is wrong: the laptop team's
Under twenty wrong ones, 2 and 3 are shown and nothing follows. **No number here moves a bar of the lamp's:** how often a real speaker would be lost by a stricter one no list can tell, only two people who sit there."""
import argparse
import collections
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost_where
import played_lines
import surely_wrong
import three_models as day_of

SOFT_DB, ENOUGH = 12, 20
# As in `right_face.py`, which has beside it what each would cost whoever did speak; the first is `speaker.rs` as it is.
STRICTER = [(fit, seconds) for fit in (lost_where.SAID_IT, -0.25, 0.0, 0.5) for seconds in (1, 2, 3)]
LOUD, SECONDS, FIT = ("under 12 dB", "12 dB and more", "not known"), ("1", "2", "3 and more", "none in the record"), ("-0.75 to 0", "over 0", "under -0.75", "not known")


def told_by(day, line, who):
    """(how many seconds of `who`'s lips lie in the line, how well they fit it in the middle of them)."""
    fits = {end_us: fit for (name, end_us), (fit, _) in day.near_reads(line["from"], line["end"]) if name == who and lost_where.tells(end_us, line["from"], line["end"])}
    return len(fits), sum(fits.values()) / len(fits) if fits else None


def nearest(day, line):
    """`told_by` of the face in view whose lips fit the line best, whoever the world named."""
    names = {name for (name, _), _ in day.near_reads(line["from"], line["end"])}
    return max((told_by(day, line, name) for name in names), key=lambda one: -9 if one[1] is None else one[1], default=(0, None))


def read(rows, seen, wrong):
    """{(table, row, whether wrong): lines}."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day, loud, found = day_of.Day(rows), {}, collections.Counter()
    for _, topic, body in rows:
        if topic == day_of.LINE and body.get("final") and body.get("sound"):
            loud.setdefault(body["line"], body["sound"].get("over_room_db"))
    for name in seen:
        decibels = loud.get(name)
        found["loud", LOUD[2] if decibels is None else LOUD[decibels >= SOFT_DB], name in wrong] += 1
        line, how = day.lines.get(name), day.said.get(name)
        if name not in wrong:
            seconds, fit = nearest(day, line) if line else (0, None)
            found["seconds", SECONDS[min(seconds, 3) - 1] if seconds else SECONDS[3], False] += 1
            found["fit", FIT[3] if fit is None else FIT[2] if fit < lost_where.SAID_IT else FIT[fit > 0], False] += 1
            continue
        # `Day` keeps lines of a second and more.
        seconds, fit = told_by(day, line, how[0][1]) if line and how and how[0][0] == "face" else (0, None)
        found["seconds", SECONDS[min(seconds, 3) - 1] if seconds else SECONDS[3], True] += 1
        found["fit", FIT[3] if fit is None else FIT[2] if fit < lost_where.SAID_IT else FIT[fit > 0], True] += 1
        found["with a read", "", True] += fit is not None
        for bar, least in STRICTER:
            found["left", (bar, least), True] += fit is not None and fit >= bar and seconds >= least
    return found


def show(found):
    """Prints the tables and what follows from each; returns the three words."""
    print("\n| over the room | with a face in view | surely wrong |\n|---|---:|---:|")
    of = {row: (found["loud", row, True], found["loud", row, True] + found["loud", row, False]) for row in LOUD}
    for row, (bad, every) in of.items():
        print(f"| {row} | {every} | {bad}{f', {100 * bad / every:.0f} of 100' if every else ''} |")
    (soft, softs), (aloud, alouds) = of[LOUD[0]], of[LOUD[1]]
    first = "too few on one side" if min(softs, alouds) < ENOUGH else "**the soft lines make it worse: the three commits come out**" if soft / softs - aloud / alouds > 0.1 else "the soft lines aren't what makes it"
    print(f"\n1. {first}\n")
    words, all_ = [first], sum(bad for bad, _ in of.values())
    for n, (table, rows, bad, yes, no) in enumerate((("seconds", SECONDS, SECONDS[0], "half or more by one second alone", "not by one second alone"), ("fit", FIT, FIT[0], "half or more just over the bar", "the lips fit in earnest")), 2):
        print(f"| {'seconds of lips' if table == 'seconds' else 'how well they fit'} | surely wrong | of |\n|---|---:|---:|\n" + "\n".join(f"| {row} | {found[table, row, True]} | {found[table, row, True] + found[table, row, False]} |" for row in rows))
        words.append("too few wrong ones" if all_ < ENOUGH else yes if 2 * found[table, bad, True] >= all_ else no)
        print(f"\n{n}. {words[-1]}\n")
    # What a stricter bar would leave of them. No bar of the count's own: `right_face.py` says over two people what each costs.
    lines = sum(every for _, every in of.values())
    print(f"| fits from | and over | still wrong, of {lines} lines |\n|---:|---:|---:|")
    for bar, least in STRICTER:
        left = found["left", (bar, least), True]
        print(f"| {bar} | {least} s | {left}, {100 * left / max(1, lines):.0f} of 100 |")
    print(f"\nof {all_} wrong ones {found['with a read', '', True]} have a read in the record; the others can't be reckoned and aren't in it")
    return words


def test():
    host, zero, rows, said = 5_000_000, 1_010_000, [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - 5_000) * 1000})], {}
    # name, loudness, whether the world gives it to f1, and the fits of f1's seconds in it
    plan = [("a", 8, True, [-0.5]), ("b", 9, True, [0.5, 1.5]), ("c", 20, True, [-0.2, -0.6, -0.1]), ("d", 20, False, [-2.0]), ("e", None, True, []), ("f", 5, False, [-1.0])]
    for n, (name, decibels, face, fits) in enumerate(plan):
        at = zero + n * 10_000
        for k in range(12):
            second = k // 4
            lips = {"lips": {"fit": fits[second], "end_us": (at + 1000 * (second + 1)) * 1000 - host * 1}} if second < len(fits) else {}
            rows.append((at + 250 * k + 50, day_of.FACES, {"faces": [{"id": "f1", "ymin": 0.1, "ymax": 0.4, "yaw": 0.1, "speaking": {"state": "yes", "score": 1, **lips}}]}))
        rows.append((at + 3_000, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": at * 1000 - host, "sound": {"for_ms": 3_000, **({} if decibels is None else {"over_room_db": decibels})}}))
        said[name] = ("face", "face 1") if face else (None, None)
    rows.append((zero + 90_000, day_of.WORLD, {"people": [{"track": "t1", "face": {"n": 1, "ids": ["f1"]}}], "said": said}))
    found = read(sorted(rows, key=lambda row: row[0]), [one[0] for one in plan], {one[0] for one in plan if one[2]})
    assert [found["left", how, True] for how in ((lost_where.SAID_IT, 1), (lost_where.SAID_IT, 2), (lost_where.SAID_IT, 3), (0.0, 1), (0.0, 2), (0.5, 3))] == [3, 2, 1, 1, 1, 0] and found["with a read", "", True] == 3
    assert {key: n for key, n in found.items() if n and key[0] not in ("left", "with a read")} == {("loud", LOUD[0], True): 2, ("loud", LOUD[0], False): 1, ("loud", LOUD[1], True): 1, ("loud", LOUD[1], False): 1, ("loud", LOUD[2], True): 1, ("seconds", "1", True): 1, ("seconds", "2", True): 1,
                                                         ("seconds", "3 and more", True): 1, ("seconds", SECONDS[3], True): 1, ("fit", FIT[0], True): 2, ("fit", FIT[1], True): 1, ("fit", FIT[3], True): 1,
                                                         ("seconds", "1", False): 2, ("fit", FIT[2], False): 2}, found
    assert show(found) == ["too few on one side", "too few wrong ones", "too few wrong ones"]
    made = lambda soft, aloud, one, near: collections.Counter({("loud", LOUD[0], True): soft, ("loud", LOUD[0], False): 40 - soft, ("loud", LOUD[1], True): aloud, ("loud", LOUD[1], False): 40 - aloud, ("seconds", "1", True): one,
                                                              ("seconds", "2", True): soft + aloud - one, ("fit", FIT[0], True): near, ("fit", FIT[1], True): soft + aloud - near})
    assert show(made(16, 11, 14, 13)) == ["**the soft lines make it worse: the three commits come out**", "half or more by one second alone", "the lips fit in earnest"]
    assert show(made(15, 11, 12, 13)) == ["the soft lines aren't what makes it", "not by one second alone", "half or more just over the bar"]
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--played", action="append", default=[], metavar="FOLDER")
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not (asked.files and asked.since and asked.day and asked.played):
        ask.error("--day, --from, --played and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    rows = sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])
    played = [one for one in played_lines.plays(asked.played) if since <= one[0] <= until]
    theirs = played_lines.lines(rows, played, day_of.LINE, day_of.VERDICT)
    seen, wrong = surely_wrong.of_the_other(rows, surely_wrong.faces_told(asked.files, since, until), theirs)
    print(f"{len(theirs)} lines of {len(played)} plays, {len(seen)} with a face in view, {len(wrong)} surely wrong" + (" · **no verdict, fewer than half of the plays found**" if 2 * len(theirs) < len(played) else ""))
    show(read(rows, seen, set(wrong)))


if __name__ == "__main__":
    main()
