#!/usr/bin/env python3
"""Offline check for entirely lost Qwen starts. No model, journal or sheet needed.

    python3 -B qwen_coverage.py RECORD 2026-12-30 15:45:04 16:50:04
    python3 -B qwen_coverage.py --test

Include the freshness lookback at the beginning. Use files extending on both
sides. The range includes FROM and excludes TO (ICT). Only compare starts
within a single lamp run, with an anchor on either side. Adjacent numbers
say nothing about lost answers, hidden text or clock accuracy. Even an
unbroken sequence needs independent confirmation of a single run.
"""
import argparse
import re
import zlib

from door_lag import Index
from lamp_d4 import with_me
from qwen_hours import windows


def audit(rows, start, stop):
    # Use the same set of distinct round-one clock/change asks as D4.
    index = Index.read(rows)
    ordered = sorted((at, key) for key, at in index.asks.items())
    before = [step for step in ordered if step[0] < start]
    inside = [step for step in ordered if start <= step[0] < stop]
    after = [step for step in ordered if step[0] >= stop]
    if not before or not after:
        return len(inside), None, "missing outside anchor"

    # Stream allocates the number before handing off to the day record.
    # Side questions have their own suffix. Never infer a loss from time.
    run = previous = None
    holes = 0
    for at, key in before[-1:] + inside + after[:1]:
        if key in index.conflicts or len(index.by_time[at]) != 1:
            return len(inside), None, "ambiguous record"
        match = re.fullmatch(r"((?:[A-Za-z0-9]{1,8}-)?[0-9]+)-([1-9][0-9]{0,19})", key)
        if not match:
            return len(inside), None, "unrecognized step"
        prefix, number = match[1], int(match[2])
        if run is not None:
            if run != prefix:
                return len(inside), None, "run changed"
            if number <= previous:
                return len(inside), None, "order changed"
            holes += number - previous - 1
        run, previous = prefix, number
    return len(inside), holes, "between anchors"


def test():
    def ask(n, at, prefix="abc12345-123", **extra):
        return dict(by="stream", what="asked", id=f"{prefix}-{n}", at_ms=at,
                    facts=dict({"model": "Qwen", "cause": "change"}, **extra))

    left, first, last, right = ask(6, 9), ask(7, 10), ask(8, 89), ask(9, 90)
    data = [left, first, last, right]
    assert audit(data[::-1] + [first, ask("7-fits", 44, cause="fits")], 10, 90)[:2] == (2, 0)
    assert audit([left, first, right, ask(8, 89, round=2)], 10, 90)[:2] == (1, 1)
    assert audit([left, last, right], 10, 90)[:2] == (1, 1)
    assert audit([left, right], 10, 90)[:2] == (0, 2)
    assert audit([left, ask(7, 90)], 10, 90)[:2] == (0, 0)
    for bad in [data[:-1], data[1:], [], data + [ask(7, 11)], data + [ask(10, 90)],
                [left, ask(1, 12, "456"), right], [left, ask(10, 19), right],
                [left, ask("bad", 18), right]]:
        assert audit(bad, 10, 90)[1] is None
    print("Coverage fixtures passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("args", nargs="*")
    opts = parser.parse_args()
    if opts.test:
        test()
    elif len(opts.args) == 4:
        folder, day, begin, end = opts.args
        try:
            n, gaps, reason = audit(with_me.rows(folder), *windows(day, begin, end))
        except (ValueError, OSError, OverflowError, zlib.error):
            raise SystemExit("Check record and clocks. Coverage unknown.") from None
        print("Starts", n, "missing numbers", gaps if gaps is not None else "unknown", reason)
        if gaps != 0:
            raise SystemExit("Sequence unconfirmed. Withhold credit pending independent evidence.")
        print("No skipped number. Check run continuity and recording independently.")
    else:
        parser.error("Give RECORD DAY FROM TO or --test")
