#!/usr/bin/env python3
"""Lamp-side Qwen timing by ICT hour. One build and one capture per invocation.

    python3 -B qwen_hours.py RECORD 2026-12-30 16:45 19:00
    python3 -B qwen_hours.py RECORD 2026-12-30 19:00 05:00
    python3 -B qwen_hours.py --test

An earlier end is next day. Each clock/change request belongs to its start
hour. Join the end by ID even beyond the hour or the selected interval.
First text includes interrupted streams. Completion uses took_ms on whole
answers only. The two percentiles are not additive. No network or saved text.
"""
import argparse
import io
from collections import Counter
from contextlib import redirect_stdout
from datetime import datetime

from door_lag import Index, number, rank
from lamp_d4 import timestamp, with_me
from qwen_input import records

HOUR = 3_600_000


def windows(day, start, end):
    first, stop = timestamp(day, start), timestamp(day, end)
    if stop == first:
        raise ValueError("Empty window")
    if stop < first:
        stop += 24 * HOUR
    return first, stop


def intervals(start, stop):
    while start < stop:
        limit = min(stop, (start // HOUR + 1) * HOUR)
        yield start, limit
        start = limit


def clock(at):
    return datetime.fromtimestamp(at / 1000, with_me.ZONE).strftime("%d %H:%M:%S")


def summary(values):
    if not values:
        return "–"
    return f"{rank(values, 50)} / {rank(values, 90)}"


def report(rows, start, stop):
    low = high = None
    invalid = 0

    def record():
        nonlocal low, high, invalid
        for row in rows:
            if not isinstance(row, dict):
                continue
            at = row.get("at_ms")
            if number(at):
                low = at if low is None else min(low, at)
                high = at if high is None else max(high, at)
            if row.get("by") != "stream":
                continue
            facts = row.get("facts")
            if (row.get("what") == "asked" and isinstance(facts, dict)
                    and facts.get("cause") in ("clock", "change")
                    and facts.get("round", 1) == 1 and (not number(at) or start <= at < stop)
                    and (not number(at) or not row.get("id") or not facts.get("model"))):
                invalid += 1
            yield row

    index = Index.read(record())
    if low is None:
        raise ValueError("No dated rows")
    print("ICT by start. Nearest-rank p50 / p90 ms. First includes cuts. Whole excludes them.")
    print("First and whole by 2s use ALL starts as divisor. Record edges cannot prove continuity.")
    print("| from – until | starts | first timed | first | first by 2s | whole | whole timed | whole time | whole by 2s | failed | other end | unmatched | conflicts | edges |")
    print("|---|" + "---:|" * 13)
    groups = []
    for begin, end in intervals(start, stop):
        totals, firsts, durations = Counter(), [], []
        for key, at in index.asks.items():
            if not begin <= at < end:
                continue
            totals["starts"] += 1
            state, first = index.timing(key)
            if state in ("missing end", "conflict"):
                totals[state] += 1
                continue
            if first is not None:
                firsts.append(first)
            _, outcome, _, _, took = index.ends[key]
            if outcome == "whole":
                totals["whole"] += 1
                if number(took):
                    durations.append(took)
            elif outcome == "failed":
                totals["failed"] += 1
            elif outcome:
                totals["other"] += 1
            else:
                totals["missing end"] += 1
        n = totals["starts"]
        totals.update(first=len(firsts), timed=len(durations),
                      first_fast=sum(t <= 2000 for t in firsts),
                      whole_fast=sum(t <= 2000 for t in durations))
        assert n == sum(totals[k] for k in ("whole", "failed", "other", "missing end", "conflict"))
        cells = [f"{clock(begin)} – {clock(end)}", n, len(firsts), summary(firsts),
                 totals["first_fast"], totals["whole"], len(durations), summary(durations),
                 totals["whole_fast"], totals["failed"], totals["other"], totals["missing end"],
                 totals["conflict"], "short" if low > begin or high < end else "covered"]
        print("| " + " | ".join(map(str, cells)) + " |")
        groups.append(totals)
    print("Unusable clock/change starts (unplaced included)", invalid)
    if not any(group["starts"] for group in groups):
        print("No starts. No latency measurement.")
    return groups


def test():
    start, end = windows("2026-12-30", "23:45", "02:00")
    boundary = start + 900_000

    def step(key, at, first, took, outcome):
        return [dict(by="stream", id=key, what="asked", at_ms=at,
                     facts=dict(round=1, cause="clock", model="qwen")),
                dict(by="stream", id=key, what="answered", at_ms=at + took,
                     facts=dict(round=1, first_ms=first, took_ms=took, ended=outcome))]

    rows = [dict(by="world", at_ms=start - 1), dict(by="world", at_ms=end)]
    rows += step("private-a", start, 800, 2000, "whole")
    rows += step("private-b", boundary - 1, 2000, 5000, "whole")
    rows += step("private-c", boundary, 900, 4000, "failed")
    rows += step("private-d", boundary + 1, None, 500, "cut")
    rows += step("private-e", boundary + 2, 250, 1000, "whole")[:1]
    rows += step("private-f", boundary + 3, 2001, 1000, "whole")
    rows += step("private-g", end, 1, 100, "whole")
    rows += step("private-h", start, 55, 1000, "whole") + step("private-h", start, 56, 1000, "whole")
    with redirect_stdout(io.StringIO()) as out:
        a, b, c = report(reversed(rows * 2), start, end)
    assert "private" not in out.getvalue()
    assert "800 / 2000" in out.getvalue() and "2000 / 5000" in out.getvalue()
    assert (a["starts"], a["first_fast"], a["whole_fast"], a["conflict"]) == (3, 2, 1, 1)
    assert (b["starts"], b["first"], b["whole"], b["failed"], b["other"], b["missing end"]) == (4, 1, 1, 1, 1, 1)
    assert c["starts"] == 0
    print("Hourly fixtures passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("window", nargs="*", metavar="RECORD DAY FROM TO")
    args = parser.parse_args()
    if args.test:
        test()
    elif len(args.window) == 4:
        folder, *bounds = args.window
        try:
            report(records(folder), *windows(*bounds))
        except (OSError, ValueError, OverflowError):
            raise SystemExit("Check the record and ICT time range.") from None
    else:
        parser.error("Give RECORD YYYY-MM-DD FROM TO or --test.")
