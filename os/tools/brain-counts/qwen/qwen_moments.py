#!/usr/bin/env python3
"""D4 arrivals and first thought after talk. Offline. See qwen_moments.md.

    python3 -B qwen_moments.py RECORD 2026-12-30 16:45 18:00 --history-from 16:35
    python3 -B qwen_moments.py RECORD 2026-12-31 08:30 09:30 --history-from 08:20 --sheet MARKS.csv
"""
import argparse
from bisect import bisect_left
from collections import Counter, deque
import csv
import io
import re

from door_lag import Index, number
from lamp_d4 import LIMIT_MS, TEN_MIN, alike, bag, timestamp, with_me
from qwen_hours import windows
from qwen_input import records

KINDS = ("arrival", "after-talk")


def thought(text):
    # Match the decorated record labels accepted by ec66714066.
    if not isinstance(text, str):
        return None
    for line in text.splitlines():
        label, colon, rest = re.sub(r"^[.)]*", "", line.strip().lstrip("-*#0123456789")).strip().partition(":")
        if colon and label.strip().strip("*").lower() == "thought":
            value = rest.strip().strip("*").strip()
            return bag(value) if value else None
    return None


def sheet(lines, start, stop):
    reader = csv.DictReader(lines, strict=True)
    columns = reader.fieldnames or []
    if not {"event_id", "at_ms", "kind", "truth"} <= set(columns) or len(set(columns)) != len(columns):
        raise ValueError("Check headers")
    seen, events = set(), []
    for row in reader:
        if None in row or None in row.values():
            raise ValueError("Missing cell")
        key, at, kind, truth = (row[k].strip() for k in ("event_id", "at_ms", "kind", "truth"))
        if not key or key in seen or not at.isdecimal() or not start <= int(at) < stop:
            raise ValueError("Missing, duplicate or out of range")
        if kind not in KINDS or truth not in ("yes", "no", "?"):
            raise ValueError("Invalid category")
        seen.add(key)
        events.append((int(at), kind, truth))
    if not events:
        raise ValueError("No events")
    return sorted(events)


def candidates(rows, history, start, stop):
    """Keep only the derived words for freshness and the open/closed bit."""
    words, talking, conflict = {}, {}, set()
    low = high = None

    def record():
        nonlocal low, high
        for row in rows:
            if not isinstance(row, dict):
                continue
            at = row.get("at_ms")
            if number(at):
                low = at if low is None else min(low, at)
                high = at if high is None else max(high, at)
            if row.get("by") != "stream" or not number(at) or at < history:
                continue
            key, what = row.get("id"), row.get("what")
            if not isinstance(key, str) or not key:
                continue
            if what == "facts":
                state = with_me.of(row, "words", "world", "conversation_open")
                if talking.setdefault(key, state) != state:
                    conflict.add(key)
            elif what == "answered" and with_me.of(row, "facts", "round") in (None, 1):
                value = thought(with_me.of(row, "words", "text") or "")
                if words.setdefault(key, value) != value:
                    conflict.add(key)
            yield row

    index = Index.read(record())
    if low is None or low > start or high < stop:
        raise ValueError("Capture does not bracket interval")
    past, previous, steps = deque(), None, []
    uncertain_until = None
    for at, key in sorted((at, key) for key, at in index.asks.items() if at < stop):
        if key in conflict or key in index.conflicts or len(index.by_time[at]) != 1:
            raise ValueError("Conflicting steps or ambiguous order")
        closed = previous is True and talking.get(key) is False
        previous = talking.get(key)
        while past and at - past[0][0] > TEN_MIN:
            past.popleft()
        value = words.get(key)
        _, outcome, _, _, took = index.ends.get(key, (None,) * 5)
        if outcome != "whole":
            result = "incomplete" if outcome else "missing"
        elif not number(took):
            result = "unknown duration"
        elif took > LIMIT_MS:
            result = "late"
        elif value is None or len(value) < 2:
            result = "short or withheld"
        elif any(alike(value, earlier) for _, earlier in past):
            result = "repeat"
        elif at - max(history, low) < TEN_MIN:
            result = "short history"
        elif uncertain_until is not None and at <= uncertain_until:
            result = "unknown history"
        else:
            result = "fresh timely"
        # A missing end may have been whole. A withheld whole thought may
        # match the next one. Keep the same inclusive horizon as known repeats.
        if not outcome or (outcome == "whole" and value is None):
            uncertain_until = at + TEN_MIN
        elif outcome == "whole" and len(value) >= 2:
            past.append((at, value))
        if at >= start:
            steps.append((at, closed, result, took))
    return steps


def grade(events, steps):
    counts = {kind: Counter() for kind in KINDS}
    starts = [step[0] for step in steps]
    used = set()
    for at, kind, truth in events:
        i = bisect_left(starts, at)
        counts[kind]["events"] += 1
        if i == len(steps):
            counts[kind]["no ask"] += 1
            continue
        if i in used:
            raise ValueError("Two events use the same first thought")
        used.add(i)
        began, closed, result, took = steps[i]
        if kind == "after-talk" and not closed:
            result = "close unconfirmed"
        counts[kind][result] += 1
        if result == "fresh timely":
            counts[kind]["truth " + truth] += 1
            if began - at + took <= LIMIT_MS:
                counts[kind]["also by event deadline"] += 1
                if truth == "yes":
                    counts[kind]["verified by event deadline"] += 1
    return counts


def display(steps, events):
    closes = Counter(result for _, closed, result, _ in steps if closed)
    print("Starts", len(steps), "first closed after open", sum(closes.values()), dict(sorted(closes.items())))
    print("Record only. Truth ungraded. A step can be late even when a later retry succeeds.")
    if not events:
        return
    for kind, values in grade(events, steps).items():
        n, verified = values["events"], values["truth yes"]
        print(kind, dict(sorted(values.items())))
        print("Verified fresh whole by 2 s from ask", verified, "of", n,
              "from witnessed event", values["verified by event deadline"], "of", n)
        if n < 10:
            print("Under ten witnessed events. No score.")


def test():
    base = 1_800_000_000_000
    rows = [{"at_ms": base - TEN_MIN}, {"at_ms": base + 60_000}]

    def step(key, at, open_, text, took=1000, ended="whole"):
        def row(what, when, **fields):
            rows.append(dict(by="stream", id=key, at_ms=base + when, what=what, **fields))
        row("facts", at, words={"world": {"conversation_open": open_}})
        row("asked", at, facts={"round": 1, "model": "qwen", "cause": "change"})
        row("answered", at + took, facts={"ended": ended, "took_ms": took},
            words={"text": "1. **Thought:** " + text})

    step("a", -3000, True, "red field")
    step("b", 1500, False, "red field")
    step("c", 5000, True, "loud noise", ended="failed")
    step("d", 9500, False, "blue box", 2000)
    step("e", 13000, False, "orange light", 2001)
    steps = candidates(reversed(rows * 2), base - TEN_MIN, base, base + 60000)
    assert [x[2] for x in steps] == ["repeat", "incomplete", "fresh timely", "late"]
    assert [x[1] for x in steps] == [True, False, True, False]
    events = sheet(io.StringIO(f"event_id,at_ms,kind,truth\na,{base},after-talk,yes\nb,{base+4000},arrival,yes\nc,{base+9000},after-talk,?\nd,{base+30000},arrival,no\n"), base, base + 60000)
    results = grade(events, steps)
    assert results["arrival"] == {"events": 2, "incomplete": 1, "no ask": 1}
    assert results["after-talk"]["truth ?"] == 1 and results["after-talk"]["truth yes"] == 0
    assert grade([(base+9500, "arrival", "yes")], steps)["arrival"]["verified by event deadline"] == 1
    assert grade([(base+9499, "arrival", "yes")], steps)["arrival"]["verified by event deadline"] == 0
    assert grade([(base+9500, "arrival", "no")], steps)["arrival"]["truth yes"] == 0
    assert candidates(rows, base, base, base+60000)[0][2] == "short history"
    for bad in ([(base, "arrival", "no"), (base+1, "arrival", "yes")],):
        try:
            grade(bad, steps)
        except ValueError:
            continue
        raise AssertionError("shared first thought")
    # Results 8220254979: a truthful, quick thought can still be a repeat.
    for mode, expected in (("whole", "repeat"), ("withheld", "unknown history"),
                           ("missing", "unknown history"), ("failed", "fresh timely"),
                           ("unlabelled", "unknown history"), ("blank", "unknown history")):
        rows = [{"at_ms": base - TEN_MIN}, {"at_ms": base + 60000}]
        step("earlier", -6000, True, "red field", ended="failed" if mode == "failed" else "whole")
        if mode == "missing":
            rows.pop()
        elif mode in ("withheld", "unlabelled", "blank"):
            rows[-1]["words"] = {"withheld": {}, "unlabelled": {"text": "no field"},
                                 "blank": {"text": "Thought: "}}[mode]
        step("now", 400, False, "red field", 800)
        steps = candidates(reversed(rows * 2), base - TEN_MIN, base, base + 60000)
        assert steps[0][2] == expected, (mode, steps)
        for kind in KINDS:
            counts = grade([(base, kind, "yes")], steps)[kind]
            assert counts["events"] == 1
            assert counts["truth yes"] == counts["verified by event deadline"] == int(mode == "failed")
    rows = [{"at_ms": base - TEN_MIN}, {"at_ms": base + 60000}]
    step("hidden", -TEN_MIN, True, "not visible")
    rows[-1]["words"] = {}
    step("boundary", 0, False, "garden wall")
    step("beyond", 1200, False, "winter snowfall")
    step("again", 3000, False, "garden wall")
    steps = candidates(rows, base - TEN_MIN, base, base + 60000)
    assert [step_[2] for step_ in steps] == ["unknown history", "fresh timely", "repeat"]
    print("Moment fixtures passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("args", nargs="*")
    parser.add_argument("--sheet")
    parser.add_argument("--history-from")
    parser.add_argument("--test", action="store_true")
    opts = parser.parse_args()
    if opts.test:
        test()
    elif len(opts.args) == 4 and opts.history_from:
        try:
            folder, day, begin, end = opts.args
            start, stop = windows(day, begin, end)
            history = timestamp(day, opts.history_from)
            if history > start:
                raise ValueError("Bad history")
            events = []
            if opts.sheet:
                with open(opts.sheet, encoding="utf-8-sig", newline="") as stream:
                    events = sheet(stream, start, stop)
            display(candidates(records(folder), history, start, stop), events)
        except (ValueError, csv.Error, OSError, OverflowError):
            raise SystemExit("Check record coverage, conflicts, sheet and clocks. No score.") from None
    else:
        parser.error("Give RECORD DAY FROM TO --history-from TIME [--sheet FILE] or --test")
