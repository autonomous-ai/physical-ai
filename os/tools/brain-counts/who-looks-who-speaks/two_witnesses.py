#!/usr/bin/env python3
"""The world names whoever's lips fit a line, and the ears give the line the number of a voice. Nothing lays the two side by side (D6, "it says a name, and it isn't mine", 30 Dec, #13196). Would the voice have known better, from what
had been heard *before*? From the bus's record; no model, nothing written, counts alone.

    python3 -B two_witnesses.py --day YYYY-MM-DD --from HH:MM [--to HH:MM] --played FOLDER [--played FOLDER ...] FILE...
    python3 -B two_witnesses.py --test

FILE, `--played` and which names are surely wrong: as in `surely_wrong.py`. `face_and_voice.py` asks the voice too, by the lines before *and after*, to judge a day; a lamp has only those before, and so has this.

Of each line of a second and more with a face beside it at the end, whose voice has a number that isn't a guess: the earlier lines of that voice since the record's start, by the numbers as they were known when this one was over.
- **a no**: that very person was in view, their lips were read in it, and plainly did not fit (under -1.75, `speaker.rs`). *This voice speaks while their mouth doesn't.*
- **a yes**: their lips fitted it (-0.75 and more).
Three ways a name could be held back: **any no** · **more noes than yeses** · **a no and never a yes**.

**Bars, from before any run,** for each way by itself: of the surely wrong names at least half held back, and of the other names at most 1 in 10 *of those that could be held back at all*: the voice is known, was heard before, and that person's lips
were read plainly in one of those lines. Twenty at least of either, and of the surely wrong ones those without a known voice count as not held back. Of all other names the share is smaller, and says how new the voices were in a short stretch: a lamp that
stands there all day has heard each before. So what is lost is also shown for voices with five earlier lines or more: *any no* can only grow with them.
**The other names may be right or wrong, nobody wrote it down:** so what is lost there is the most it can cost, and a "missed" by the second bar is no proof that right names go.
**What follows.** A way that holds both, on each stretch that is counted, is worth a question to whoever owns `speaker.rs`, and the same count over two people who sit there; no more. None that does: the voice isn't the witness that is missing, and
the reading of the lips is where to look. It's a list's loudspeaker: one voice through many lines, so it is found out sooner than a stranger who says one thing."""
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

ENOUGH = 20
SURE = 99       # `HeardSound::SURE`: under it a voice's number is a guess
WAYS = {"any no": lambda no, yes: no > 0, "more noes than yeses": lambda no, yes: no > yes, "a no and never a yes": lambda no, yes: no > 0 and not yes}


def fitted(day, line, who):
    """The mean fit of `who`'s lips over the seconds of the line, or None."""
    fits = {end_us: fit for (name, end_us), (fit, _) in day.near_reads(line["from"], line["end"]) if name == who and lost_where.tells(end_us, line["from"], line["end"])}
    return sum(fits.values()) / len(fits) if fits else None


def read(rows):
    """{line: (noes, yeses, how many earlier lines of the voice), or None without a voice that is known} of each line named a face at the end."""
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day, voices, over, found = day_of.Day(rows), {}, [], {}
    for _, topic, body in rows:
        if topic != day_of.LINE:
            continue
        for one in body.get("voices") or []:
            voices[one["of"]] = (one.get("voice"), one.get("sure"))
        name, line = body.get("line"), day.lines.get(body.get("line"))
        if not body.get("final") or line is None or name in over:
            continue
        voices.setdefault(name, ((body.get("sound") or {}).get("voice"), (body.get("sound") or {}).get("sure")))
        known = lambda of: None if voices[of][1] is not None and voices[of][1] < SURE else voices[of][0]
        how = day.said.get(name)
        if how and how[0][0] == "face":
            voice, who = known(name), how[0][1]
            if voice is None:
                found[name] = None
            else:
                before = [fitted(day, day.lines[one], who) for one in over if known(one) == voice]
                found[name] = (sum(fit is not None and fit < lost_where.DID_NOT for fit in before), sum(fit is not None and fit >= lost_where.SAID_IT for fit in before), len(before))
        over.append(name)
    return found


def show(found, wrong):
    """Prints the table; returns {way: word}."""
    bad, rest = ([how for name, how in found.items() if (name in wrong) == so] for so in (True, False))
    print(f"\n| of the names told at the end, lines of a second and more | surely wrong | all others |\n|---|---:|---:|\n| all | {len(bad)} | {len(rest)} |")
    for what, so in (("the voice has no number, or a guessed one", lambda how: how is None), ("the voice was never heard before", lambda how: how is not None and not how[2]),
                     ("heard before, and that person's lips never read plainly in it", lambda how: how is not None and how[2] and not how[0] and not how[1])):
        print(f"| {what} | {sum(map(so, bad))} | {sum(map(so, rest))} |")
    could = [how for how in rest if how and (how[0] or how[1])]
    often = [how for how in could if how[2] >= 5]
    words = {}
    for way, held in WAYS.items():
        caught, lost, late = (sum(how is not None and held(*how[:2]) for how in some) for some in (bad, could, often))
        words[way] = "too few" if min(len(bad), len(could)) < ENOUGH else "**held**" if 2 * caught >= len(bad) and 10 * lost <= len(could) else "missed: " + " and ".join(
            what for what, so in (("holds back too few wrong ones", 2 * caught < len(bad)), ("costs too many others", 10 * lost > len(could))) if so)
        print(f"| held back by **{way}** | {caught} | {lost} of the {len(could)} that could be; {late} of {len(often)} with five earlier lines or more |")
    print()
    for way, word in words.items():
        print(f"- {way}: {word}")
    return words


def test():
    host, zero = 5_000_000, 1_010_000

    def play(plan):
        """`plan`: (voice, how sure, the fit of f1's lips or None, whether the world names f1, and what the line says later of an earlier one's voice)."""
        rows, said = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - 5_000) * 1000})], {}
        for n, (voice, sure, fit, face, *later) in enumerate(plan):
            at = zero + n * 10_000
            for k in range(8):
                lips = {} if fit is None else {"lips": {"fit": fit, "end_us": (at + 1000 * (k // 4 + 1)) * 1000 - host}}
                rows.append((at + 250 * k + 50, day_of.FACES, {"faces": [{"id": "f1", "ymin": 0.1, "ymax": 0.4, "yaw": 0.1, "speaking": {"state": "no", "score": 1, **lips}}]}))
            sound = {"for_ms": 2_000, **({} if voice is None else {"voice": voice}), **({} if sure is None else {"sure": sure})}
            rows.append((at + 2_000, day_of.LINE, {"line": f"l{n}", "final": True, "words": "x", "start_us": at * 1000 - host, "sound": sound, "voices": later}))
            said[f"l{n}"] = ("face", "face 1") if face else (None, None)
        rows.append((zero + 900_000, day_of.WORLD, {"people": [{"track": "t1", "face": {"n": 1, "ids": ["f1"]}}], "said": said}))
        return read(sorted(rows, key=lambda row: row[0]))

    # A loudspeaker's voice, 7: twice without their mouth, then it "fits" twice. Their own, 1. A guess and none. What comes later doesn't count for a line that is over.
    found = play([(7, None, -3.0, False), (1, None, 1.0, True), (7, 99, -2.0, False), (7, None, 0.5, True), (7, None, 0.5, True), (1, None, 1.0, True), (7, 98, 0.5, True), (None, None, 0.5, True), (1, None, -3.0, False), (7, None, None, True)])
    assert found == {"l1": (0, 0, 0), "l3": (2, 0, 2), "l4": (2, 1, 3), "l5": (0, 1, 1), "l6": None, "l7": None, "l9": (2, 2, 4)}, found
    # An earlier line's voice put right by a later line counts from then on; between -1.75 and -0.75 it's neither.
    found = play([(3, None, -3.0, False), (7, None, 0.5, True), (8, None, -1.0, False), (7, None, 0.5, True, {"of": "l0", "voice": 7, "sure": 99}, {"of": "l2", "voice": 7})])
    assert found == {"l1": (0, 0, 0), "l3": (1, 1, 3)}, found
    # Of the others, `new` more have a voice that nobody knows or that was never heard before: nothing could hold those back, so they lighten no bar.
    made = lambda caught, of, lost, others, new=0, how=(1, 5, 9): ({**{f"w{n}": (1, 0, 3) if n < caught else (0, 2, 2) for n in range(of)}, **{f"o{n}": how if n < lost else (0, 3, 3) for n in range(others)},
                                                                    **{f"n{n}": None if n % 2 else (0, 0, 0) for n in range(new)}}, {f"w{n}" for n in range(of)})
    assert show(*made(10, 20, 5, 50)) == {way: "**held**" for way in WAYS}
    words = show(*made(9, 20, 6, 50))
    assert words == {"any no": "missed: holds back too few wrong ones and costs too many others", "more noes than yeses": "missed: holds back too few wrong ones", "a no and never a yes": "missed: holds back too few wrong ones"}, words
    assert set(show(*made(19, 19, 0, 50)).values()) == {"too few"}
    # Every name that could be held back is, and all the rest are new voices: that is no 5 in 50.
    assert set(show(*made(20, 20, 5, 5, 45)).values()) == {"too few"}
    assert set(show(*made(20, 20, 20, 25, 400, (2, 0, 9))).values()) == {"missed: costs too many others"}
    print("\nthe script's own test: green")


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
    show(read(rows), set(wrong))


if __name__ == "__main__":
    main()
