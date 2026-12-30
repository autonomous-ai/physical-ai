#!/usr/bin/env python3
"""Match d4-cards.html to a single real lamp's record, offline, without printing its words.

    python3 -B d4_views.py RECORD --day 2026-12-30 --times 10:00:00 10:00:30 10:01:00 10:01:30 10:02:00 10:02:30 10:03:00 10:03:30 10:04:00 10:04:30 10:05:00
    python3 -B d4_views.py --test

Use the ten actual display starts and the finish in UTC+7, HH:MM:SS or
HH:MM:SS.mmm. Keep the milliseconds from the guide. Mark an omitted slot with x.
Only one uninterrupted build and clock, with ten minutes of history. A keeper
can check the selected answers privately by ask time, then repeat the command
with --marks='+?-???????' (ten marks in sheet order). + means the whole answer
is true and explicitly gives the right digit or dot count, - a wrong answer,
? unclear or unread. Never infer correctness from a frame or an unrelated number.
A frame right at a handoff needs independent confirmation. Leave it ? if unsure.
"""
import argparse
from datetime import datetime

from lamp_d4 import TEN_MIN, measure, with_me

CARDS = ("large 7", "small 4", "1 dot", "2 dots", "3 dots",
         "large 4", "small 7", "2 dots", "3 dots", "1 dot")


def switches(day, times):
    def stamp(clock):
        whole, dot, fraction = clock.partition(".")
        if dot and (len(fraction) != 3 or not fraction.isdecimal()):
            raise ValueError("Use HH:MM:SS or HH:MM:SS.mmm for each display time")
        time = datetime.strptime(f"{day} {whole}", "%Y-%m-%d %H:%M:%S")
        return int(time.replace(tzinfo=with_me.ZONE).timestamp()) * 1000 + int(fraction or 0)

    bounds = [stamp(clock) for clock in times]
    if len(bounds) != 11 or any(a >= b for a, b in zip(bounds, bounds[1:])):
        raise ValueError("Use ten increasing starts and the finish, all on the same day")
    return bounds


def select(rows, bounds, marks):
    """Choose before examining answers. A stale frame cannot qualify a new slot."""
    if len(marks) != 10 or set(marks) - set("+-?x"):
        raise ValueError("Use exactly ten marks from + - ? x")
    asks, replies = {}, {}
    for row in rows:
        if not isinstance(row, dict) or row.get("by") != "stream":
            continue
        at = row.get("at_ms")
        if type(at) is not int or at < bounds[0] - TEN_MIN:
            continue
        facts = row.get("facts") or {}
        key = row.get("id")
        if row.get("what") == "answered" and facts.get("round", 1) == 1:
            # A reply can arrive after the last card. Ignore exact file overlaps,
            # refuse conflicting replies rather than picking by file order.
            if key and replies.setdefault(key, row) != row:
                raise ValueError("Conflicting answers for a step. Check the record")
        elif (row.get("what") == "asked" and at < bounds[-1] and facts.get("round") == 1
              and facts.get("cause") in ("clock", "change")
              and "qwen" in str(facts.get("model")).lower()):
            entry = {k: row.get(k) for k in ("by", "id", "at_ms", "at_us", "what", "facts")}
            if not key or asks.setdefault(key, entry) != entry:
                raise ValueError("Missing or conflicting step identity. Check the record")
    kept = list(asks.values()) + [replies[key] for key in asks if key in replies]
    ordered = sorted(asks.values(), key=lambda ask: ask["at_ms"])
    for start, stop, mark in zip(bounds, bounds[1:], marks):
        if mark == "x":
            yield ("-", "-", "-", "skipped", "?", False)
            continue
        for ask in ordered:
            at, tick, pictures = ask["at_ms"], ask["at_us"], ask["facts"].get("pictures")
            if not start <= at < stop or pictures == []:
                continue
            if (type(tick) is not int or not isinstance(pictures, list)
                    or not all(type(p) is int and 0 < p <= tick for p in pictures)):
                yield ("-", "-", "-", "unknown clock", "?", False)
                break
            # pictures and at_us are monotonic microseconds. Only at_ms is wall time.
            age = tick - max(pictures)
            if age > (at - start) * 1000:
                continue
            sums, times, _ = measure(kept, at, at + 1, at - TEN_MIN, "picture")
            c = sums["picture"]
            if c["asked"] != 1:
                yield ("-", "-", "-", "tied asks", "?", False)
                break
            clock = datetime.fromtimestamp(at / 1000, with_me.ZONE).strftime("%H:%M:%S.%f")[:-3]
            state = ("missing" if c["missing"] else "incomplete" if c["incomplete"] else
                     "short" if c["too_short"] else "repeat" if c["repeated"] else "fresh")
            ms = times["picture"][0] if times["picture"] else "-"
            truth = mark if c["whole"] else "?"
            yield (clock, (at - start) - (age + 999) // 1000, ms, state, truth,
                   bool(c["both"] and truth == "+"))
            break
        else:
            yield ("-", "-", "-", "no new frame", "?", False)


def report(results):
    print("| card | ask UTC+7 | newest frame ms into card | answer ms | thought | keeper | meets all |")
    print("|---|---|---:|---:|---|---|---:|")
    for card, (at, frame, ms, state, truth, passed) in zip(CARDS, results):
        print(f"| {card} | {at} | {frame} | {ms} | {state} | {truth} | {int(passed)} |")
    print("Confirmed fresh, true and within 2s", sum(r[-1] for r in results), "of 10")
    print("Unverified or unavailable", sum(r[-2] == "?" for r in results), "of 10")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("record", nargs="+")
    parser.add_argument("--day", required=True)
    parser.add_argument("--times", nargs=11, required=True)
    parser.add_argument("--marks", default="?" * 10)
    args = parser.parse_args()
    bounds = switches(args.day, args.times)
    rows = (row for folder in args.record for row in with_me.rows(folder))
    results = list(select(rows, bounds, args.marks))
    report(results)
    if all(r[0] == "-" for r in results):
        raise SystemExit("No matched requests. Check the window, clocks and recording before grading.")


def test():
    import contextlib
    import io
    import gzip
    import json
    import pathlib
    import tempfile

    clocks = [f"10:{n // 2:02d}:{n % 2 * 30:02d}" for n in range(11)]
    bounds = switches("2026-12-30", clocks)
    guide = switches("2026-12-30", [f"{t}.{675 + n:03d}" for n, t in enumerate(clocks)])
    assert guide == [t + 675 + n for n, t in enumerate(bounds)]

    def step(slot, offset, thought, ms=2000, age=500, model="Qwen"):
        at = bounds[slot] + offset
        tick = 1000000000 + 1000 * (at - bounds[0])
        base = {"at_ms": at, "at_us": tick, "by": "stream", "id": f"private-{at}"}
        ask = {"model": model, "cause": "change", "round": 1,
               "pictures": [tick - 40000000, tick - age * 1000]}
        return [dict(base, what="asked", facts=ask),
                dict(base, what="answered", at_ms=at+ms, facts={"ended": "whole", "took_ms": ms},
                     words={"text": f"thought: {thought}"})]

    # The first frame is one millisecond too old. A reply can finish after the guide.
    edges = step(0, 1174, "before switch") + step(0, 1176, "after switch")
    edges += step(10, 684, "last visible") + step(10, 685, "after finish")
    cards = list(select(edges, guide, "+" * 10))
    assert cards[0][:2] == ("10:00:01.176", 1)
    assert cards[-1][0] == "10:05:00.684"
    assert list(select(edges[-2:], guide, "+" * 10))[-1][3] == "no new frame"

    rows = step(0, -3000, "garden wall") + step(0, 100, "stale frame")
    rows += step(0, 900, "another model", model="other")
    ask, answer = step(0, 1000, "garden wall")
    rows += [ask, answer] + step(0, 6000, "later better")
    rows += step(1, 1000, "first missing")[:1] + step(1, 5000, "later complete")
    rows += step(2, 2000, "old frame", age=2001)
    rows += step(3, 3000, "too late", 2001)
    rows += step(4, 4000, "wrong answer")
    rows += step(5, 5000, "skipped card")
    rows += step(6, 6000, "bad clock", age=-1)
    rows += step(7, 7000, "partial answer")
    rows[-1]["facts"]["ended"] = "failed"
    rows += step(8, 8000, "tiny") + step(9, 29999, "final private")
    with tempfile.TemporaryDirectory() as folder:
        with gzip.open(pathlib.Path(folder, "day.fixture.jsonl.gz"), "wt") as out:
            for row in reversed(rows + rows):
                print(json.dumps(row), file=out)
        results = list(select(with_me.rows(folder), bounds, "++++-x++++"))
    assert [r[3] for r in results] == ["repeat", "missing", "no new frame", "fresh", "fresh",
                                      "skipped", "unknown clock", "incomplete", "short", "fresh"]
    assert results[0][:2] == ("10:00:01.000", 500)
    assert results[3][2] == 2001 and results[4][-2] == "-"
    assert [n for n, r in enumerate(results) if r[-1]] == [9]
    assert all(not r[-1] for r in select(rows, bounds, "?" * 10))
    assert len(list(select([], bounds, "?" * 10))) == 10
    tied = rows + [dict(ask, id="another-step")]
    assert list(select(tied, bounds, "+" * 10))[0][3] == "tied asks"
    for conflict in [dict(ask, at_us=12), dict(answer, words={})]:
        try:
            list(select(rows + [conflict], bounds, "+" * 10))
        except ValueError:
            continue
        raise AssertionError("conflicting records must stop the count")
    output = io.StringIO()
    with contextlib.redirect_stdout(output):
        report(results)
    assert "private" not in output.getvalue() and "garden wall" not in output.getvalue()
    print("D4 picture fixture checks passed")


if __name__ == "__main__":
    import sys
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        main()
