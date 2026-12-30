#!/usr/bin/env python3
"""Row 4 of #13196 (8218945541). Reader-marked event to first text at the lamp.

    python3 -B door_lag.py --old RECORD BEFORE.csv --new RECORD DOOR.csv
    # Add --friend act to select only events marked act in the friend column.
    # Repeat --old and --new for pair two, in corresponding order.
    python3 -B door_lag.py --check RECORD 2026-12-30 15:50:04 16:50:04
    python3 -B door_lag.py --test

Private CSV per hour, UTF-8, one row per agreed moment. Columns event_id,at_ms,
thought_id. Use first knowable time in Unix milliseconds, even after retries.
Optional coverage (full/gap) and uncertainty_ms (nonnegative integer) carry
the sealed readers' evidence. Without them the sheet asserts full coverage
and exact clocks. Never drop those columns when there are gaps or rounding.
After sealing the event list, mark the FIRST whole thought that actually covers
it. Leave thought_id empty for a miss. Alternatively use asked_ms (exact Unix ms
of the same thought's start). Multiple events can share a thought.
Use the same event_id within each window only once. Across paired sheets for
one day a repeated (event_id, at_ms) is an error. Pool events, not quantiles. Never pick
the next ask by proximity. The script checks the link and clock, not meaning.

--check only audits the record on its own (ICT, start inclusive, end exclusive).
A word here is the first Piece::Text, not speech or the time a fact is mentioned.
The estimate anchors first_ms to the recorded ask tick. It includes the wait
before asking. An interrupted answer does not settle the event. Keep the records
and marks on the same machine. Output is aggregate only. No network or model.

A miss is later than any answer, so it stands last and p50 / p90 are of all
events. For uncertain links or clocks, show bounds from instant to never on
each side. Report the observed comparison separately from Quiet 2's exploratory
shuffle. Use recorded centers in the shuffle even with rounded marks. Its
result assumes comparable rounding and exchangeability across both sides.
A gap still blocks the shuffle. Events sharing a thought can be dependent. A shuffle assumes the two
groups exchangeable and cannot establish equal speed.
"""
import argparse
import csv
import random
import zlib
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from typing import Optional

from lamp_d4 import timestamp, with_me


NEVER = 10**15
DEALS = 2000


def rank(times, p):
    times = sorted(times)
    return times[(len(times) * p - 1) // 100]


def by_lot(before, door, p, deals=DEALS):
    """How many ms later the door's percentile is, and in what share of deals it is as much or more."""
    later, all_, draw = rank(door, p) - rank(before, p), before + door, random.Random(1)
    as_much = 0
    for _ in range(deals):
        draw.shuffle(all_)
        as_much += rank(all_[len(before):], p) - rank(all_[:len(before)], p) >= later
    return later, (as_much + 1) / (deals + 1)


def number(value):
    return type(value) is int and value >= 0


@dataclass
class Index:
    asks: dict = field(default_factory=dict)
    ends: dict = field(default_factory=dict)
    conflicts: set = field(default_factory=set)
    by_time: dict = field(default_factory=lambda: defaultdict(set))

    @classmethod
    def read(cls, rows):
        data = cls()
        for row in rows:
            if not isinstance(row, dict) or row.get("by") != "stream":
                continue
            key, at, facts = row.get("id"), row.get("at_ms"), row.get("facts")
            if not isinstance(key, str) or not key or not isinstance(facts, dict):
                continue
            if facts.get("round", 1) != 1:
                continue
            if row.get("what") == "asked":
                model = str(facts.get("model", "")).lower()
                if facts.get("cause") not in ("change", "clock") or "qwen" not in model:
                    continue
                if not number(at):
                    data.conflicts.add(key)
                    continue
                data.by_time[at].add(key)
                table, value = data.asks, at
            elif row.get("what") == "answered":
                table = data.ends
                value = (at, facts.get("ended"), facts.get("first_ms"),
                         facts.get("last_ms"), facts.get("took_ms"))
            else:
                continue
            if table.setdefault(key, value) != value:
                data.conflicts.add(key)
        return data

    def timing(self, key):
        if key in self.conflicts:
            return "conflict", None
        if key not in self.asks:
            return "unknown ask", None
        if key not in self.ends:
            return "missing end", None
        end, state, first, last, took = self.ends[key]
        whole = state == "whole"
        if (not all(map(number, (end, first, took))) or end < self.asks[key] + first
                or first > took or (last is not None and
                                    (not number(last) or not first <= last <= took))):
            return ("bad clock" if whole else "incomplete"), None
        return ("whole" if whole else "incomplete"), first


@dataclass(frozen=True)
class Mark:
    at: int
    thought: str
    asked: Optional[int]
    event: str = ""
    friend: str = ""
    coverage: str = "full"
    error: int = 0


def marks(lines):
    reader = csv.DictReader(lines, strict=True)
    columns = reader.fieldnames or []
    if (not {"event_id", "at_ms"} <= set(columns)
            or not {"thought_id", "asked_ms"}.intersection(columns)
            or len(set(columns)) != len(columns)):
        raise ValueError("Need unique columns event_id,at_ms and thought_id or asked_ms.")
    seen = set()
    for row in reader:
        if None in row or None in row.values():
            raise ValueError("Wrong number of fields in the sheet.")
        event = row["event_id"].strip()
        if not event or event in seen:
            raise ValueError("Missing or repeated event_id in sheet.")
        seen.add(event)
        at = row["at_ms"].strip()
        asked = row.get("asked_ms", "").strip()
        if not at.isdecimal() or (asked and not asked.isdecimal()):
            raise ValueError("Expected integer timestamps in milliseconds.")
        if any(len(x) != 13 for x in (at, asked) if x):
            raise ValueError("Expected Unix milliseconds, not seconds or microseconds.")
        friend = row.get("friend", "").strip().lower()
        if "friend" in columns and friend not in ("act", "might", "no"):
            raise ValueError("Unknown friend category.")
        coverage = row.get("coverage", "full").strip()
        error = row.get("uncertainty_ms", "0").strip()
        if coverage not in ("full", "gap") or not error.isdecimal() or int(error) >= NEVER:
            raise ValueError("Invalid coverage or clock uncertainty.")
        yield Mark(int(at), row.get("thought_id", "").strip(), int(asked) if asked else None,
                   event, friend, coverage, int(error))
    if not seen:
        raise ValueError("Empty event sheet.")


@dataclass
class Count:
    status: Counter = field(default_factory=Counter)
    samples: list = field(default_factory=list)
    errors: list = field(default_factory=list)

    def add(self, index, sheet):
        for mark in sheet:
            # A later link in a gap cannot prove it was the first covering thought.
            if mark.coverage == "gap":
                self.status["recording gap"] += 1
                continue
            key = mark.thought
            if mark.asked is not None:
                matches = index.by_time.get(mark.asked, set())
                if (key and key not in matches) or (not key and len(matches) != 1):
                    self.status["unresolved start"] += 1
                    continue
                key = key or next(iter(matches))
            if not key:
                self.status["miss"] += 1
                continue
            status, first = index.timing(key)
            if status == "whole":
                wait = index.asks[key] - mark.at
                if wait < 0:
                    status = "ask predates event"
                else:
                    self.samples.append((wait, first, wait + first))
                    self.errors.append(mark.error)
            self.status[status] += 1

    def every(self):
        """ms from event to first text of all settled events, a miss as NEVER."""
        return [sample[2] for sample in self.samples] + [NEVER] * self.status["miss"]

    def percentiles(self, column):
        times = sorted(sample[column] for sample in self.samples)
        if not times:
            return None
        return tuple(times[(len(times) * p - 1) // 100] for p in (50, 90))


def bounds(count, p):
    # Rank each endpoint independently. Subtracting the uncertainty of the
    # middle observation after sorting would miss changes of order.
    errors = count.errors or [0] * len(count.samples)
    assert len(errors) == len(count.samples)
    lows, highs = [], []
    for (_, first, total), error in zip(count.samples, errors):
        lows.append(max(first, total - error))
        highs.append(min(NEVER - 1, total + error))
    missed = count.status["miss"]
    unknown = sum(count.status.values()) - len(lows) - missed
    return (rank(lows + [NEVER] * missed + [0] * unknown, p),
            rank(highs + [NEVER] * (missed + unknown), p))


def comparison(old, new):
    """Compare the most favorable and least favorable assignments of unknown lags."""
    if new[0] > old[1]:
        return "LATER"
    if new[1] < NEVER and new[1] <= old[0]:
        return "NO LATER"
    return "UNKNOWN"


def display(pair):
    low, high = ("never" if ms == NEVER else str(ms) for ms in pair)
    return low if low == high else f"[{low}, {high}]"


def report(before, door):
    print("Nearest-rank p50 / p90 in ms, timed events only. Percentiles do not add.")
    print("| side | events | timed | explicit misses | other unresolved | to ask | ask to first | event to first |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|")
    for side, result in (("before", before), ("door", door)):
        n = sum(result.status.values())
        timed, missed = len(result.samples), result.status["miss"]
        cells = [side, n, timed, missed, n - timed - missed]
        for col in range(3):
            pair = result.percentiles(col)
            cells.append(" / ".join(map(str, pair)) if pair else "–")
        print("| " + " | ".join(map(str, cells)) + " |")
    for side, result in (("before", before), ("door", door)):
        print(side, dict(sorted(result.status.items())), "uncertain timed events",
              sum(error > 0 for error in result.errors), "maximum ±ms", max(result.errors, default=0))
    if not sum(before.status.values()) or not sum(door.status.values()):
        print("No events on at least one side. UNKNOWN")
        return None
    old, new = before.every(), door.every()
    settled = all(len(r.every()) == sum(r.status.values()) for r in (before, door))
    if settled and any(any(r.errors) for r in (before, door)):
        print("Shuffle uses recorded centers, assuming comparable rounding on both sides.")
    decisions = []
    diagnostic = "NOT SHOWN TO BE LATER"
    for p in (50, 90):
        a, b = bounds(before, p), bounds(door, p)
        decisions.append(comparison(a, b))
        print(f"All events, a miss last, p{p}: before {display(a)}, door {display(b)}. {decisions[-1]}")
        if settled and not (a[0] == b[0] == NEVER):
            later, chance = by_lot(old, new, p)
            if later > 0 and chance <= 0.05:
                diagnostic = "LATER"
            print(f"Exploratory shuffle p{p}: {100 * chance:.2f}% as much later or more")
    observed = "LATER" if "LATER" in decisions else "UNKNOWN" if "UNKNOWN" in decisions else "NO LATER"
    print("Observed p50 and p90 together:", observed)
    if not settled or any(rank(old, p) == rank(new, p) == NEVER for p in (50, 90)):
        return None
    print("Shuffle at 5% per percentile (assumes exchangeable events):", diagnostic)
    return diagnostic


def check(index, start, end):
    if start >= end:
        raise ValueError("Expected one increasing time window.")
    states = Counter()
    fast = unknown = 0
    for key, at in index.asks.items():
        if start <= at < end:
            status, first = index.timing(key)
            states[status] += 1
            unknown += first is None
            fast += first is not None and first <= 2000
    if not states:
        raise ValueError("No Qwen thought starts in this window.")
    print("Record only, no event links. Starts", sum(states.values()), dict(sorted(states.items())))
    print("First text within 2 s of start including cuts", fast, "unknown", unknown)
    return states, fast, unknown


def compare(old, new, friend=None):
    if len(old) != len(new):
        raise ValueError("Match each before window with one door window.")
    seen = set()
    totals = (Count(), Count())
    pairs = []
    for pair in zip(old, new):
        results = []
        for total, (record, sheet) in zip(totals, pair):
            with open(sheet, encoding="utf-8-sig", newline="") as file:
                events = list(marks(file))
            for mark in events:
                key = (mark.event, mark.at)
                if key in seen:
                    raise ValueError("Repeated event across sheets.")
                seen.add(key)
            index = Index.read(with_me.rows(record))
            if not index.asks:
                raise ValueError("No Qwen thought starts in record.")
            side = Count()
            if friend:
                if any(not mark.friend for mark in events):
                    raise ValueError("Need a complete friend column for this comparison.")
                events = [mark for mark in events if mark.friend == friend]
            side.add(index, events)
            results.append(side)
            total.samples.extend(side.samples)
            total.errors.extend(side.errors)
            total.status.update(side.status)
        pairs.append(results)
    if len(pairs) > 1:
        for number_, pair in enumerate(pairs, 1):
            print("Pair", number_)
            report(*pair)
        print("Pooled events")
    report(*totals)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--test", action="store_true")
    group.add_argument("--check", nargs=4, metavar=("RECORD", "DAY", "FROM", "TO"))
    group.add_argument("--old", nargs=2, action="append", metavar=("RECORD", "SHEET"))
    parser.add_argument("--new", nargs=2, action="append", metavar=("RECORD", "SHEET"))
    parser.add_argument("--friend", choices=("act", "might", "no"))
    args = parser.parse_args()
    if args.friend and not args.old:
        parser.error("--friend needs two marked sheets.")
    if bool(args.old) != bool(args.new):
        parser.error("Give --old and --new together.")
    if args.test:
        import unittest
        unittest.main(module="test_door_lag", argv=["test_door_lag"])
        return
    elif args.check:
        record, day, start, end = args.check
        check(Index.read(with_me.rows(record)), timestamp(day, start), timestamp(day, end))
    else:
        compare(args.old, args.new, args.friend)


if __name__ == "__main__":
    try:
        main()
    except (OSError, csv.Error, ValueError, OverflowError, zlib.error):
        raise SystemExit("Check record, sheet columns, unique events and clocks. No comparison.") from None
