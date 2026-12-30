#!/usr/bin/env python3
"""It came back to one subject and the voice's judge had it as about none of its earlier remarks (`same_subject.py`, #13122, 29 December). Had the earlier remark been let go by then, or was the judge shown it and wrong?

    python3 -B judge_saw.py --journal FILE... --bus BUS... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] [--subject NAME=WORDS]...
    python3 -B judge_saw.py --test

FILE: `journalctl -u pai-mind -o short-unix` (or short-iso-precise), also .gz. BUS as in `same_subject.py`, whose subjects these are. No model is asked and no word is printed: clocks, names of subjects, counts.

`pai-mind` keeps its remarks only while whoever is there now was there (`own_remarks`, `Company`), and says in its journal of how many things a wish is about none. **Shown** is that number, from the 20 s before the remark; **since** is how many
remarks of its own it has made from the earlier one on that subject to this one, the earlier one with them. Beside the remarks it is shown its other lines of the last ten minutes, so:

- **let go**: shown fewer than since. The earlier one can't have been among them · **not asked**: no such line, as with nothing of its own left to hold a wish against, or no answer in time: the next column has which
- **perhaps shown**: as many or more. Its answers of ten minutes are among them, and in those 20 s the judge may have said it of another wish, so this is read one by one · **found**: the decision itself names an earlier one, and whether anybody had taken it up · **a yes that isn't in the decision**: the journal has a yes in those 20 s and the decision none, so it was said of another wish (two of three "found" on 29 December) · **picked one and took it back**: it named an earlier one and then denied that it was about that thing

**Who had asked** (`act/request`) stands beside each. One that nobody asked for on the bus, as a skill's in the lamp's own words, stands apart and is in no verdict (Quiet 2's HOLD, 29 December, 18:26): whether the judge is asked of those at all
is what their row shows.

**The journal of that moment isn't here**: not one line of `pai-mind`'s, whatever it says, in those 20 s. The lamp keeps its own for an hour or three alone (Reviewer 6, 8204673602 on #13165), and "not asked" there would put the blame on what is kept. Such a repeat is in no
verdict. The same line in two files that overlap is one.

**Set before the run,** for those that somebody asked for. Let go or nothing left, in more than half of those that weren't found: the fact is missing, and the mend is in what is kept and for whom. Perhaps shown in more than half: the small question is wrong, and it is counted by
itself on these very lines. Under ten repeats: too few for either, read one by one and added to the next day."""
import argparse
import bisect
import collections
import datetime
import gzip
import re
import sys

import same_subject
from same_subject import SUBJECTS, ZONE, real_talk

UNIX, ISO = re.compile(r"^(\d{9,}\.\d+)\s"), re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:[.,]\d+)?)([+-]\d\d:?\d\d|Z)")
NONE_OF = re.compile(r"what it wishes to bring up is about none of the (\d+) things it said to them")
KNOWN = re.compile(r"it wishes to bring up what it said .*about the same thing: Some\(\"yes\"\)")
DENIED = re.compile(r"it wishes to bring up what it said .*about the same thing: ")
UNKNOWN = "whether it brought this up before isn't known"
BEFORE_MS = 20_000
WAYS = FOUND, GONE, LEFT, NO_ANSWER, PERHAPS, OTHER, NO, UNWRITTEN = ("found", "let go", "not asked, nothing said of it", "not asked in time", "perhaps shown", "a yes that isn't in the decision", "picked one and took it back", "the journal of that moment isn't here")


def when(line):
    """The ms of a journal line, or none."""
    if found := UNIX.match(line):
        return float(found[1]) * 1000
    if found := ISO.match(line):
        zone = found[2].replace("Z", "+00:00")
        zone = zone if ":" in zone else zone[:3] + ":" + zone[3:]
        return datetime.datetime.fromisoformat(found[1].replace(",", ".") + zone).timestamp() * 1000
    return None


def judged(lines):
    """[(ms, way, how many it was held against or none)] in the order they were written."""
    out = []
    for line in lines:
        way = (OTHER, None) if KNOWN.search(line) else (NO, None) if DENIED.search(line) else (NO_ANSWER, None) if UNKNOWN in line else (PERHAPS, int(found[1])) if (found := NONE_OF.search(line)) else None
        if way and (at := when(line)):
            out.append((at, *way))
    return sorted(set(out), key=lambda one: one[0])


def left_out(lines, begin, end):
    """What of the judge's lines isn't counted, and why: "nothing there" and "nothing read" look alike else (the PM's try of 30 Dec, 8205577087 on #13165)."""
    its = [line for line in lines if any(one.search(line) for one in (NONE_OF, KNOWN, DENIED)) or UNKNOWN in line]
    times = [when(line) for line in its]
    dark, outside = times.count(None), sum(at is not None and not begin - BEFORE_MS <= at < end for at in times)
    return f"of {len(its)} lines of the judge's in the journal's files, {outside} lie outside the hours asked for (--from, --to) and {dark} have a clock that can't be read" if outside or dark else None


def count(said, journal, subjects, by, written=None):
    """[(subject, ms, minutes since, way, shown, since, who asked for it or none)] of each repeat. `written`: the ms of every line of the journal, or none to take it as whole."""
    out = []
    there = lambda at: written is None or bisect.bisect_right(written, at) > bisect.bisect_left(written, at - BEFORE_MS)
    for name, words in subjects.items():
        match, last = re.compile(words, re.I | re.S), None
        for n, (at, text, wish, judge) in enumerate(said):
            if not match.search(text):
                continue
            if last is not None:
                near = [one for one in journal if at - BEFORE_MS <= one[0] <= at]
                _, way, shown = near[-1] if near else (at, LEFT if there(at) else UNWRITTEN, None)
                since = n - last
                way = judge.replace("about an earlier one", FOUND) if judge != same_subject.NOT else GONE if shown is not None and shown < since else way
                out.append((name, at, (at - said[last][0]) / 60_000, way, shown, since, by.get(wish)))
            last = n
    return sorted(out, key=lambda one: one[1])


def tell(repeats, journal):
    print(f"{len(journal)} times the judge said something of an earlier remark in these files\n\n| when | subject | asked for by | minutes since | the earlier one | shown | since |\n|---|---|---|---:|---|---:|---:|")
    for name, at, minutes, way, shown, since, who in repeats:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S} | {name} | {who or 'no ask on the bus'} | {minutes:.0f} | {way} | {'-' if shown is None else shown} | {since} |")
    asked = [one for one in repeats if one[6] and one[3] != UNWRITTEN]
    ways, others = collections.Counter(one[3] for one in asked), collections.Counter(one[3] for one in repeats if not one[6] and one[3] != UNWRITTEN)
    print("\nasked for: " + " · ".join(f"{way} {n}" for way, n in ways.most_common()) + "\nno ask on the bus, in no verdict: " + " · ".join(f"{way} {n}" for way, n in others.most_common()))
    if unwritten := sum(one[3] == UNWRITTEN for one in repeats):
        print(f"{UNWRITTEN}, so in no verdict: {unwritten}")
    if not journal:
        return print("no line of the judge's in the journal: nothing is told by this")
    if len(asked) < 10:
        return print("fewer than ten repeats that were asked for: too few to say, read one by one")
    missed = sum(n for way, n in ways.items() if not way.startswith(FOUND))
    verdict = "a fact is missing: the earlier one was let go" if (ways[GONE] + ways[LEFT]) * 2 > missed else "it was shown, and the small question is wrong" if ways[PERHAPS] * 2 > missed else "neither in more than half"
    print(verdict)
    return verdict


def test():
    minute, base = 60_000, 1_798_500_000_000
    note = lambda at, text: f"{(base + at) / 1000:.6f} lamp pai-mind[7]: pai-mind: {text}"
    none_of = lambda at, n: note(at, f"what it wishes to bring up is about none of the {n} things it said to them: no")
    lines = [none_of(5 * minute - 900, 1), none_of(30 * minute - 900, 1), note(50 * minute - 900, UNKNOWN), none_of(60 * minute - 40_000, 9),
             note(70 * minute - 900, 'it wishes to bring up what it said 10 min ago: about the same thing: Some("yes"), taken up since: Some("no"), somebody may be hurt: None'), "no clock on this one"]
    assert when("2026-12-29T09:27:22.500000+0700 lamp x") == when("2026-12-29T02:27:22.500000Z x") == datetime.datetime(2026, 12, 29, 2, 27, 22, 500_000, datetime.timezone.utc).timestamp() * 1000
    none, known = same_subject.NOT, same_subject.KNEW_OPEN
    said = [(base + at * minute, text, f"s-{at}-1", judge) for at, text, judge in ((0, "Dusty in here.", none), (5, "So much dust.", none), (20, "You look tired.", none), (30, "Dust again.", none), (50, "The dust!", none), (60, "Dusty.", none), (70, "Dust.", known))]
    by = {wish: "thought" for _, _, wish, _ in said}
    got = count(said, judged(lines), SUBJECTS, by)
    assert [(round(one[2]), *one[3:6]) for one in got] == [(5, PERHAPS, 1, 1), (25, GONE, 1, 2), (20, NO_ANSWER, None, 1), (10, LEFT, None, 1), (10, "found, left open", None, 1)], got
    tell(got, judged(lines))
    assert tell(got * 3, judged(lines)) == "neither in more than half"
    yes, no = lines[4], lines[4].replace('Some("yes")', 'Some("no")')
    last = [*said[:-1], (*said[-1][:3], none)]
    assert [count(last, judged([line]), SUBJECTS, by)[-1][3] for line in (yes, no)] == [OTHER, NO]
    # Quiet 2's: eight the judge wasn't asked of, as nobody had asked for them, and six that were shown whole. Nothing had been let go.
    one = lambda way, who, n: [("dust", base, 9, way, 3, 2, who)] * n
    assert tell(one(LEFT, None, 8) + one(PERHAPS, "thought", 6), judged(lines)) is None
    assert tell(one(LEFT, None, 20) + one(PERHAPS, "thought", 10), judged(lines)) == "it was shown, and the small question is wrong"
    assert tell(one(GONE, "thought", 10), judged(lines)) == "a fact is missing: the earlier one was let go"
    # Nothing counted, and why: the hours, or a clock it can't read. Whole: no word on it.
    assert left_out(lines, base, base + 90 * minute) is None and "of 5 lines of the judge's in the journal's files, 5 lie outside" in left_out(lines, base + 90 * minute, base + 99 * minute)
    assert "0 lie outside the hours asked for (--from, --to) and 1 have a clock" in left_out(["Dec 30 06:12:01 lamp pai-mind[7]: pai-mind: " + UNKNOWN], base, base + minute)
    # The journal of the last hour alone: what lies before it isn't "not asked", and a line that is in two files is one.
    late = [none_of(60 * minute - 40_000, 9), note(60 * minute - 5_000, "anything"), *lines[4:]]
    written = sorted(filter(None, map(when, late)))
    ways = [one[3] for one in count(said, judged(late * 2), SUBJECTS, by, written)]
    assert ways == [UNWRITTEN, UNWRITTEN, UNWRITTEN, LEFT, "found, left open"] and len(judged(late * 2)) == len(judged(late)), ways
    assert tell(one(UNWRITTEN, "thought", 30) + one(PERHAPS, "thought", 9), judged(lines)) is None
    assert tell(one(UNWRITTEN, "thought", 30) + one(PERHAPS, "thought", 10), judged(lines)) == "it was shown, and the small question is wrong"
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--journal", nargs="*", default=[])
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--subject", action="append", default=[])
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="17:49")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.journal or not given.bus:
        sys.exit("--journal and --bus, both")
    ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = ("voice/line", "mind/decision", "act/request")
    told = [row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end]
    said = same_subject.remarks(told)
    lines = [line for name in given.journal for line in (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace"))]
    written = sorted(filter(None, map(when, lines)))
    journal = [one for one in judged(lines) if begin - BEFORE_MS <= one[0] < end]
    if why := left_out(lines, begin, end):
        print(f"**{why}**\n")
    return tell(count(said, journal, {**SUBJECTS, **dict(one.split("=", 1) for one in given.subject)}, same_subject.wishers(told), written), journal)


if __name__ == "__main__":
    main()
