#!/usr/bin/env python3
"""A thought's first letter comes 1.8 s after it is asked, with one or two pictures as well (prints 4003 and 4004), so that within 2 s it is never whole. On what do those 1.8 s hang: how much is sent up the line, how long the text is, how full the hour?

    before_the_first_word.py RECORD --from "2026-12-29 19:35" --to "2026-12-30 03:12"
    before_the_first_word.py --test

From the lamp's own record; no model, no word printed. Whole answers of our Qwen's, each once, of thoughts begun by the clock or by something that happened, whose pictures were kept count of (`pictures_kb`, as sent).
**Held side by side within five minutes and with the same cause,** each used once, thirty pairs at least: one that is in the upper third by a measure, and one in its lower third.
- *kilobytes of pictures*, once for all and once with one picture alone, where it is the size and not the number
- *letters of text sent*, the opening and its history with it
- *letters it hadn't had*: from the first message that isn't as in the thought asked before. A service that keeps what it has read reads only from there on; whether ours does isn't known, and this would show it (Light, 8209283354). Here it is not by thirds: half of its text or more is new, beside less than half
- *seconds since the last answer was over*: whether the service still has the opening at hand. From the end of the answer, as a slow one makes the next ask late. A slow stretch still reaches over both; so what the thought *before* each of the two waited is taken off, for this measure alone, and shown for all
A thought with a part that isn't in the record is left out, and how many is printed. What else the lamp asked in between, a talk or where a thing is, isn't in it.
**Read, set before the run:** a measure counts where the middle of its pairs is 0.3 s and more. Two that count together may be one, as more pictures are more kilobytes and a longer text: then it is a pointer to both, and only a trial with the one changed parts them. None: it's the way, the queue or the reading of what is always the same, and the hours beside each other say how much the queue has.
What a Mac with a cable had for the same on 29 December: 1.0 s before the first word (the PM)."""
import collections
import datetime
import json
import pathlib
import random
import sys
import tempfile

import what_it_sees as sees
from how_quick import NEAR, middle
from what_it_sees import with_me

MEASURES = ("kilobytes of pictures", "kilobytes, one picture", "letters of text sent", "letters it hadn't had", "seconds since the last answer was over")


def read_anew(before, messages, size):
    """Letters from the first message that isn't as in the ask before it (Light)."""
    same = next((n for n, (old, new) in enumerate(zip(before, messages)) if old != new), min(len(before), len(messages)))
    return sum(size(one.get("content")) for one in messages[same:])


def asks(record, since, until):
    parts, asked, came, over = {}, {}, {}, {}
    for row in with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "part":
            parts[row["is"]] = len(row.get("text") or "")
        elif row.get("by") != "stream" or facts.get("round", 1) != 1 or not name:
            continue
        elif row.get("what") == "asked" and "qwen" in str(facts.get("model") or "").lower():
            asked.setdefault(name, (row["at_ms"], facts, with_me.of(row, "words", "messages") or []))
        elif row.get("what") == "answered":
            over.setdefault(name, row["at_ms"])
            if facts.get("ended") == "whole" and facts.get("first_ms") is not None:
                came.setdefault(name, facts["first_ms"])

    def size(content):
        if isinstance(content, dict):
            return parts[content["part"]]
        return len(content or "") if isinstance(content, str) else sum(map(size, content or []))

    out, last, before, missing = [], None, None, 0
    for name, (at, facts, messages) in sorted(asked.items(), key=lambda one: one[1][0]):
        pictures, kb = facts.get("pictures"), facts.get("pictures_kb")
        if name in came and since <= at < until and facts.get("cause") in ("clock", "change") and kb is not None and isinstance(pictures, list) and pictures:
            try:
                out.append({"at": at, "cause": facts["cause"], "first": came[name], "before": came.get(last), MEASURES[0]: kb, MEASURES[1]: kb if len(pictures) == 1 else None, MEASURES[2]: sum(size(one.get("content")) for one in messages),
                            MEASURES[3]: None if before is None else read_anew(before, messages, size), MEASURES[4]: (at - over[last]) / 1_000 if last in over else None})
            except KeyError:
                missing += 1
        last, before = name, messages
    asks.missing = missing
    return out


def pairs(found, measure):
    """(how much the lower and the upper third have in the middle, how much later the upper one's first word is, pair by pair, and the same of the thoughts before them)"""
    its = [one for one in found if one[measure] is not None]
    if len(its) < 90:
        return None, None, []
    if measure == MEASURES[3]:
        # It is a little or nearly all, and no thirds lie between.
        lower, upper = [[one for one in its if (2 * one[measure] >= one[MEASURES[2]]) is most] for most in (False, True)]
    else:
        by = sorted(one[measure] for one in its)
        low, high = by[len(by) // 3], by[2 * len(by) // 3]
        if high <= low:
            return None, None, []
        lower, upper = [one for one in its if one[measure] <= low], [one for one in its if one[measure] >= high]
    out, free = [], list(lower)
    for one in upper:
        beside = next((other for other in free if abs(other["at"] - one["at"]) <= NEAR and other["cause"] == one["cause"]), None)
        if beside:
            free.remove(beside)
            out.append((one["first"] - beside["first"], None if None in (one["before"], beside["before"]) else one["before"] - beside["before"]))
    return middle([one[measure] for one in lower]), middle([one[measure] for one in upper]), out


def tell(found):
    print(f"{len(found)} thoughts, the first letter after {middle([one['first'] for one in found])} ms in the middle, one in ten within {middle([one['first'] for one in found], 0.1)}; {getattr(asks, 'missing', 0)} left out, as a part of theirs is missing\n")
    print("| measure | the lower has | the upper has | pairs | first letter later by, ms | the thought before them, later by | |\n|---|---:|---:|---:|---:|---:|---|")
    said = {}
    for measure in MEASURES:
        low, high, some = pairs(found, measure)
        if measure == MEASURES[4]:
            some = [one for one in some if one[1] is not None]
        later, earlier = middle([one[0] for one in some]), middle([one[1] for one in some if one[1] is not None])
        its = later if measure != MEASURES[4] or not some else middle([one[0] - one[1] for one in some])
        said[measure] = None if len(some) < 30 else its >= 300
        show = lambda value: "-" if value is None else f"{value:.0f}"  # noqa: E731
        print(f"| {measure} | {show(low)} | {show(high)} | {len(some)} | {show(later)} | {show(earlier)} | {'too few' if said[measure] is None else '**counts**' if said[measure] else 'no'} |")
    hours = collections.defaultdict(list)
    for one in found:
        hours[datetime.datetime.fromtimestamp(one["at"] / 1_000, with_me.ZONE).strftime("%d., %H:00")].append(one["first"])
    print("\n| hour | thoughts | first letter, ms | one in ten within |\n|---|---:|---:|---:|\n" + "\n".join(f"| {hour} | {len(some)} | {middle(some)} | {middle(some, 0.1)} |" for hour, some in sorted(hours.items())))
    counts = [measure for measure, so in said.items() if so]
    print("\n- **" + (", ".join(counts) if counts else "none of these: the way, the queue, or the reading of what is always the same") + "**")
    return said


def test():
    def day(cost=lambda one: 0, n=1_500, slow=lambda k: 0):
        """Four thoughts a minute, or later where the one before was slow; what each costs by `cost`, and by the time of day by `slow`."""
        out, dice, at, before = [], random.Random(5), 0, None
        for k in range(n):
            one = {MEASURES[0]: dice.randrange(40, 341, 60), "n": dice.choice((1, 2)), MEASURES[2]: dice.randrange(20_000, 25_000), MEASURES[3]: dice.choice((400, 600, 900, 22_000)), MEASURES[4]: dice.uniform(2, 9)}
            one[MEASURES[1]] = one[MEASURES[0]] if one["n"] == 1 else None
            at += round(1_000 * one[MEASURES[4]])
            first = round(1_000 + cost(one) + slow(at))
            out.append({**one, "at": at, "cause": "clock", "first": first, "before": before})
            before, at = first, at + first + 1_200
        return out
    counts = lambda *some, **more: [n for n, measure in enumerate(MEASURES) if tell(day(*some, **more))[measure]]  # noqa: E731
    assert counts(lambda one: 3 * one[MEASURES[0]]) == [0, 1]
    assert counts(lambda one: 0.3 * one[MEASURES[2]]) == [2]
    assert counts(lambda one: 900 * (one[MEASURES[3]] > 20_000)) == [3], "one in four is read anew"
    assert counts(lambda one: 150 * one[MEASURES[4]]) == [4]
    assert counts(lambda one: 400 * (one["n"] == 2)) == [], "the number of pictures, and not their size"
    assert counts(slow=lambda at: 900 * (at // 3_600_000 % 2)) == [], "a slow hour is none of them"
    # Slow for a minute at a time, and the next ask late behind a slow answer: the slowness makes the gap.
    found, dice, at, before = [], random.Random(6), 0, None
    for k in range(1_500):
        gap = (6 if before and before > 1_500 else 2) + dice.random()
        at += round(gap * 1_000)
        first = 1_000 + 1_200 * (at // 60_000 % 2) + dice.randrange(100)
        found.append({"at": at, "cause": "clock", "first": first, "before": before, **dict.fromkeys(MEASURES), MEASURES[4]: gap})
        before = first
    assert tell(found)[MEASURES[4]] is False
    assert set(tell(day(n=60)).values()) == {None}
    # From the record: by its number, what it hadn't had, from the end of the answer before; a part that isn't there leaves its thought out.
    rows = [{"what": "part", "is": "p", "text": "x" * 100}, {"what": "part", "is": "q", "text": "x" * 50}]
    for n, (part, late) in enumerate((("p", "abc"), ("p", "abcd"), ("q", "ab"), ("gone", "ab"))):
        base = {"by": "stream", "id": f"s{n}"}
        rows += [{**base, "at_ms": 5_000 * n, "what": "asked", "facts": {"round": 1, "cause": "clock", "model": "qwen", "pictures": [1] * (n + 1), "pictures_kb": 10 * n}, "words": {"messages": [{"role": "system", "content": {"part": part}}, {"role": "user", "content": late}]}}, {**base, "at_ms": 5_000 * n + 2_000, "what": "answered", "facts": {"round": 1, "ended": "whole", "first_ms": 900 + n}, "words": {"text": "y"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        got = asks(folder, 0, 100_000)
    assert [tuple(one[measure] for measure in MEASURES) + (one["before"],) for one in got] == [(0, 0, 103, None, None, None), (10, None, 104, 4, 3.0, 900), (20, None, 52, 52, 3.0, 901)] and asks.missing == 1, got
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(asks(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00")))
