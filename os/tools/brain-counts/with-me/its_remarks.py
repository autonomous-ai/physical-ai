#!/usr/bin/env python3
"""What it says by itself, nobody having asked: how often an hour, how soon behind other people's talk, and does anybody take it up? From the bus alone; no model is asked, no word is printed.

    its_remarks.py --day 2026-12-30 --from 15:51 --to 16:50 FILE [FILE...]
    its_remarks.py --test
    topics: mind/decision voice/line hearing/line call/verdict

In the second head's hour of 30 December its thinking had 16 remarks said, in the first head's none (prints 4359 and 4299 on #13196). Between the two came that others' talk is thought about once they have stopped: then it is quiet, and a remark finds room.
A remark is one of the thinking's that was said (`lost_remarks.said`). **Behind others' talk:** a line that somebody said and that wasn't for the lamp had ended at most 20 s before. **Taken up:** within 20 s of its last words somebody says something that is settled as for the lamp, and begins it once the remark has begun: who was speaking to it already took nothing up.
**Into others' talk:** one of their lines had begun and wasn't over. It stands in a row of its own and goes by the bars with those behind their talk.
A line is over when it is first told as final. It is told again with better words and until the mind has it, seconds later (Reviewer 6, #13196).

**Set before any run:** *it butts in* if more than half of its remarks come behind others' talk *and* at most 1 in 10 of those is taken up. *It finds its moment* if at least 1 in 3 of them is. Between: neither. Fewer than ten behind others' talk: too few.
**And both only above chance** (Reviewer 5, #13196): in a room that talks a lot, more than half of all seconds lie within 20 s of somebody's talk. So every second of the hour is counted just as a remark that began there, and chance alone may give as many in at most 5 of 100 hours.
*It can't say* whether a remark fitted, nor whether somebody laughed or only looked up; who wasn't answered may still have liked it. Another hour has other people in it."""
import argparse
import bisect
import collections
import datetime
import math
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lost_remarks  # noqa: E402
from with_me import ZONE  # noqa: E402

BEHIND_MS = ANSWER_MS = 20_000
NOBODYS = ("nobody", "own")
RARE = 0.05
ROWS = ("behind others' talk", "behind a line for the lamp", "in a quiet of 20 s and more", "into others' talk")


def lines(told):
    """([(ms at which it was over, ms at which it began) of each line of others'], [the same of each for the lamp]). A noise and the lamp's own voice are nobody's."""
    ends, whose = {}, {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("line") and body.get("final") is True:
            over, begun, words = ends.get(body["line"], (at, at - ((body.get("sound") or {}).get("for_ms") or 0), False))
            ends[body["line"]] = over, begun, words or bool((body.get("words") or "").strip())
        elif topic == "call/verdict" and body.get("settled") is True and body.get("line"):
            whose[body["line"]] = "for it" if (body.get("called") or {}).get("open") is True else "nobody's" if body.get("said_to") in NOBODYS else "others'"
    return tuple(sorted((over, begun) for line, (over, begun, words) in ends.items() if words and whose.get(line) == name) for name in ("others'", "for it"))


class Room:
    """Where a remark falls among the lines of the hour: the same counting for the lamp's own and for any second of it."""

    def __init__(self, told):
        self.each = lines(told)
        self.over = [[over for over, _ in each] for each in self.each]
        # The earliest beginning of all lines that end there or later: is it before a moment, that moment lies in a line.
        self.begun = []
        for each in self.each:
            first = [float("inf")]
            for _, begun in reversed(each):
                first.append(min(first[-1], begun))
            self.begun.append(first[::-1])

    def falls(self, begin, over):
        """(which of ROWS, s behind that line or None, taken up)"""
        next_ = [bisect.bisect_right(each, begin) for each in self.over]
        inside = [self.begun[n][at] < begin for n, at in enumerate(next_)]
        lo, hi = bisect.bisect_right(self.over[1], over), bisect.bisect_right(self.over[1], over + ANSWER_MS)
        taken = any(begun >= begin for _, begun in self.each[1][lo:hi])
        if any(inside):
            return ROWS[3] if inside[0] else ROWS[1], 0.0, taken
        at, row = max(((self.over[n][at - 1], ROWS[n]) for n, at in enumerate(next_) if at), default=(None, ROWS[2]))
        if at is None or begin - at > BEHIND_MS:
            return ROWS[2], None, taken
        return row, (begin - at) / 1000, taken


def by_chance(told, begin, end, long):
    """(share of all seconds that lie behind or in others' talk, share of those that would be taken up), for a remark of `long` ms."""
    room = Room(told)
    there = [taken for at in range(begin, end, 1000) for row, _, taken in [room.falls(at, at + long)] if row in (ROWS[0], ROWS[3])]
    return len(there) / max(1, len(range(begin, end, 1000))), sum(there) / max(1, len(there))


def at_least(many, of, share):
    """How often chance alone gives `many` of `of` or more."""
    return sum(math.comb(of, n) * share**n * (1 - share) ** (of - n) for n in range(many, of + 1))


def count(told):
    """[(ms at which it was over, which of ROWS, s behind that line or None, taken up, how many ms it took)]"""
    room = Room(told)
    starts, out = {}, []
    for at, topic, body in told:
        if topic == "voice/line" and body.get("ask"):
            starts.setdefault(body["ask"], at)
    said = lost_remarks.said(told)
    first = {}
    for _, topic, body in told:
        if topic == "mind/decision" and body.get("cause") == "moment" and body.get("said") is True:
            each = [starts[ask] for ask in body.get("says") or [] if ask in starts]
            if each:
                first[lost_remarks.step(body.get("cause_id"))] = min(each)
    for name, over in sorted(said.items(), key=lambda one: one[1]):
        begin = first.get(name, over)
        out.append((over, *room.falls(begin, over), over - begin))
    return out


def tell(found, hours, others, chance, short=0):
    print(f"{len(found)} remarks of its own were said in {hours:.2f} h, {len(found) / hours:.1f} an hour; others said {others} lines among themselves\n")
    if short:
        print(f"{short} of the lines somebody said tell no length: whether a remark fell into one of them, or they had begun before it, can't be seen\n")
    print("| said | remarks | taken up within 20 s | s behind that line, the middle |\n|---|---:|---:|---:|")
    by = collections.defaultdict(list)
    for one in found:
        by[one[1]].append(one)
    for row in ROWS:
        waits = sorted(wait for _, _, wait, *_ in by[row] if wait is not None)
        print(f"| {row} | {len(by[row])} | {sum(one[3] for one in by[row])} | {f'{waits[len(waits) // 2]:.0f}' if waits else '–'} |")
    there = by[ROWS[0]] + by[ROWS[3]]
    many, taken = len(there), sum(one[3] for one in there)
    there_by_chance, taken_by_chance = at_least(many, len(found), chance[0]), at_least(taken, many, chance[1])
    print(f"\n| behind or in others' talk | its remarks | any second of the hour | chance alone gives as many, of 100 |\n|---|---:|---:|---:|")
    print(f"| of all, of 100 | {100 * many / max(1, len(found)):.0f} | {100 * chance[0]:.0f} | {100 * there_by_chance:.0f} |")
    print(f"| of those, taken up, of 100 | {100 * taken / max(1, many):.0f} | {100 * chance[1]:.0f} | {100 * taken_by_chance:.0f} |")
    said = "too few to say" if many < 10 else "it finds its moment" if taken * 3 >= many and taken_by_chance <= RARE else "it butts in" if taken * 10 <= many and many * 2 > len(found) and there_by_chance <= RARE else "neither"
    print(f"\n**{said}**")
    return said


def test():
    line = lambda at, name, opened=False, whom="person", long=1_000: [(at, "hearing/line", {"line": name, "words": "x", "final": True, "sound": {"for_ms": long}}), (at + 500, "call/verdict", {"line": name, "settled": True, "called": {"open": opened}, "said_to": whom})]  # noqa: E731
    remark = lambda at, n: [(at, "voice/line", {"ask": f"v-{n}"}), (at + 2_000, "voice/line", {"ask": f"v-{n}"}), (at + 2_500, "mind/decision", {"cause": "moment", "cause_id": f"s-{n}-0", "said": True, "says": [f"v-{n}"]})]  # noqa: E731

    def told(*parts):
        return sorted((row for part in parts for row in part), key=lambda row: row[0])
    def judge(*parts, end=1_200_000):
        return tell(count(told(*parts)), 1.0, 0, by_chance(told(*parts), 0, end, 2_500))
    # Behind others' talk and taken up; behind a noise it is a quiet; behind a line for the lamp.
    found = count(told(line(1_000, "a"), remark(9_000, 1), line(20_000, "b", True), line(100_000, "c", whom="nobody"), remark(105_000, 2), line(200_000, "d", True), remark(204_000, 3)))
    assert [one[1:4] for one in found] == [(ROWS[0], 8.0, True), (ROWS[2], None, False), (ROWS[1], 4.0, False)], found
    many = [part for n in range(12) for part in (line(n * 100_000, f"o{n}"), remark(n * 100_000 + 11_000, n))]
    assert judge(*many) == "it butts in"
    up = [line(n * 100_000 + 20_000, f"u{n}", True) for n in range(12)]
    # Others talk elsewhere too, and nobody turns to the lamp there: so who does behind a remark, does it for the remark.
    many += [line(n * 100_000 + more, f"e{n}-{more}") for n in range(12) for more in (30_000, 50_000, 70_000)]
    assert judge(*many, *up[:4]) == "it finds its moment" and judge(*many, *up[:2]) == "neither" and judge(*many[:18]) == "too few to say"
    # A line told once more, with better words or until it is had, was over when it was over; and who spoke to it before the remark began took nothing up.
    more = lambda at, name: [(at, "hearing/line", {"line": name, "words": "x", "final": True, "again": "better"})]  # noqa: E731
    assert count(told(line(10_000, "a"), more(16_000, "a"), remark(14_000, 1)))[0][1:4] == (ROWS[0], 4.0, False)
    assert count(told(line(10_000, "a"), more(38_000, "a"), remark(40_000, 1)))[0][1:4] == (ROWS[2], None, False)
    assert [count(told(line(10_000, "a"), remark(14_000, 1), line(18_000, "b", True, long=long)))[0][3] for long in (6_000, 1_500)] == [False, True]
    # A remark that falls into somebody's line isn't said in a quiet.
    assert [count(told(line(18_000, "a", opened, long=8_000), remark(14_000, 1)))[0][1:3] for opened in (False, True)] == [(ROWS[3], 0.0), (ROWS[1], 0.0)]
    into = [part for n in range(12) for part in (line(n * 100_000 + 14_000, f"o{n}", long=8_000), remark(n * 100_000 + 11_000, n))]
    assert judge(*into) == "it butts in"
    # The same twelve remarks where others talk all the time, and where the lamp is spoken to all the time: chance does that too.
    always = [line(n * 10_000 + 9_000, f"a{n}") for n in range(120)]
    assert judge(*always, *[remark(n * 100_000 + 11_000, n) for n in range(12)]) == "neither"
    assert judge(*always, *[line(n * 10_000 + 8_000, f"i{n}", True) for n in range(120)], *[remark(n * 100_000 + 11_500, n) for n in range(12)]) == "neither"
    assert round(at_least(8, 10, 0.5), 4) == 0.0547 and at_least(0, 0, 0.3) == 1
    # What answered somebody is no remark of its own.
    assert count(told([(1, "voice/line", {"ask": "v", "answers": "l"}), (2, "mind/decision", {"cause": "line", "said": True, "says": ["v"]})])) == []
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    begin, end = ms(given.begin), ms(given.to)
    rows = lost_remarks.real_talk
    rows.WANTED = ("mind/decision", "voice/line", "hearing/line", "call/verdict")
    told = sorted((row for name in given.files for row in rows.rows(name) if begin - BEHIND_MS <= row[0] < end + ANSWER_MS), key=lambda row: row[0])
    seen = {topic for _, topic, _ in told}
    if not {"hearing/line", "call/verdict"} <= seen:
        sys.exit(f"NOTHING READ from {given.begin} to {given.to}: of its topics only {', '.join(sorted(seen)) or 'none'}")
    found = [one for one in count(told) if begin <= one[0] < end]
    longs = sorted(one[4] for one in found) or [0]
    return tell(found, (end - begin) / 3_600_000, sum(begin <= at < end for at, _ in lines(told)[0]), by_chance(told, begin, end, longs[len(longs) // 2]), sum(begin <= at < end and at == begun for each in lines(told) for at, begun in each))


if __name__ == "__main__":
    main()
