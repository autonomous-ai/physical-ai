#!/usr/bin/env python3
"""D4. Count Qwen thoughts written by the real lamp, offline, without printing content.

    python3 -B lamp_d4.py RECORD --day 2026-12-29 --from 19:33 --to 23:59
    python3 -B lamp_d4.py RECORD --day 2026-12-30 --from 00:00 --to 04:00 --kind night
    python3 -B lamp_d4.py RECORD --day 2026-12-30 --from 15:50:04 --to 16:50:04 --history-from 15:45:04 --by-length
    python3 -B lamp_d4.py --test

--by-length adds diagnostic counts by number of input pictures and complete
answer length in Unicode characters, including all fields. These are not tokens.
A first text timestamp can survive a cut. A missing timestamp proves nothing.
Only a whole fresh answer by 2 s passes both checks. Truth still needs review.

Use one lamp and build per run. Give --kind only for an independently known
interval. --history-from limits the ten-minute lookback at a build change.
The interval includes its start and excludes its end. Files can overlap.
Use --exclude HH:MM HH:MM to count a known subset separately. It remains
part of the ten-minute history so an old thought does not become new.

One clock/change question per stream step. Keep missing and partial answers
in the denominator. Follow what_it_sees for freshness. The model's own people
line is compared with presence in world/state as a diagnostic. That agreement
cannot certify a picture or the truth of an entire thought. Only a confirmed
empty-room window lets us check a negative presence claim independently.
Neither the overlapping diagnostics nor repeated windows may be added together.
"""
import argparse
from collections import Counter, defaultdict, deque
from datetime import datetime, timedelta
import math
import re

from qwen_input import records
from what_it_sees import TEN_MIN, alike, bag, field, somebody, with_me

LIMIT_MS = 2_000
KINDS = ("work", "alone", "picture", "talk", "arrival", "after-talk", "night")
EMPTY = re.compile(r"\b(no one|nobody|no people|no person|none|empty room)\b", re.I)


def timestamp(day, clock):
    date = datetime.strptime(day, "%Y-%m-%d").replace(tzinfo=with_me.ZONE)
    if clock == "24:00":
        date += timedelta(days=1)
    else:
        time = datetime.strptime(clock, "%H:%M:%S" if clock.count(":") == 2 else "%H:%M")
        date = date.replace(hour=time.hour, minute=time.minute, second=time.second)
    return int(date.timestamp() * 1000)


def read(rows, start, end, history, counts):
    """Keep only derived features, not pictures, names, prompts or answer text."""
    requests, worlds, replies = {}, {}, {}
    for row in rows:
        if not isinstance(row, dict) or row.get("by") != "stream":
            continue
        at, key, what = row.get("at_ms"), row.get("id"), row.get("what")
        if not isinstance(at, int) or not key:
            counts["invalid"] += 1
            continue
        if at < history:
            continue
        facts = row.get("facts") or {}
        if what == "facts" and at < end:
            world = with_me.of(row, "words", "world") or {}
            faces = world.get("people_in_view")
            here = with_me.of(world, "here", "someone")
            presence = True if faces and faces > 0 else False if faces == 0 and here is False else None
            worlds[key] = (presence, world.get("conversation_open"))
        elif what == "asked" and at < end and facts.get("round") == 1:
            if facts.get("cause") not in ("clock", "change"):
                continue
            if "qwen" not in str(facts.get("model") or "").lower():
                counts["other_or_unknown_model"] += at >= start
                continue
            if key in requests:
                counts["duplicate_asks"] += at >= start
                continue
            images = facts.get("pictures")
            n = len(images) if isinstance(images, list) else None
            requests[key] = (at, n, facts["cause"])
        elif what == "answered" and facts.get("round", 1) == 1:
            if key in replies:
                counts["duplicate_replies"] += start <= at < end
                continue
            text = with_me.of(row, "words", "text") or ""
            whole = facts.get("ended") == "whole" and bool(text)
            people = field(text, "the people") or field(text, "people")
            claim = True if somebody(people) else False if EMPTY.search(people) else None
            duration = facts.get("took_ms")
            replies[key] = (whole, bag(field(text, "thought")), claim, duration, at,
                            facts.get("first_ms"), facts.get("last_ms"), len(text))
    for key, (at, pictures, cause) in sorted(requests.items(), key=lambda x: x[1][0]):
        presence, talking = worlds.get(key, (None, None))
        yield at, pictures, cause, presence, talking, replies.get(key)


def late_phase(first, last, took):
    """Where a late answer crossed the limit, as seen by the stream, not server time."""
    if not all(type(t) is int for t in (first, last, took)) or not 0 <= first <= last <= took:
        return "unknown_phase"
    if first > LIMIT_MS:
        return "before_first"
    if last > LIMIT_MS:
        return "during_text"
    return "after_last"


def measure(rows, start, end, history, kind, exclude=None, by_length=None, phases=None):
    sums, times = defaultdict(Counter), defaultdict(list)
    past = deque()
    was_open = None
    counts = Counter()
    for at, pictures, cause, presence, talking, reply in read(rows, start, end, history, counts):
        after = was_open is True and talking is False
        was_open = talking
        whole, words, claim, took, replied, first, last, length = reply or (False, set(), None, None, None, None, None, 0)
        while past and at - past[0][0] > TEN_MIN:
            past.popleft()
        eligible = whole and len(words) >= 2
        fresh = eligible and not any(alike(words, earlier) for _, earlier in past)
        if eligible:
            past.append((at, words))
        if at < start:
            continue
        if exclude and exclude[0] <= at < exclude[1]:
            counts["excluded"] += 1
            continue
        ms = took
        if ms is None and replied is not None:
            ms = replied - at
        valid = whole and type(ms) is int and ms >= 0
        quick = valid and ms <= LIMIT_MS
        phase = late_phase(first, last, took) if valid and not quick else None
        labels = [kind, cause]
        if after:
            labels.append("first after open talk")
        frames = "unknown" if pictures is None else "0" if not pictures else "1-2" if pictures <= 2 else "3+"
        labels.append("frames " + frames)
        if by_length is not None or phases is not None:
            if not whole:
                size = "incomplete" if reply else "missing"
            else:
                size = ("1-199", "200-399", "400-599", "600+")[min(length // 200, 3)]
            first_known = (type(first) is int and type(ms) is int and 0 <= first <= ms
                           and (last is None or type(last) is int and first <= last <= ms))
            for key in (("all", "all"), (frames, "all"), (frames, size)):
                if phases is not None:
                    samples = phases.setdefault(key, [])
                    if whole and late_phase(first, last, took) != "unknown_phase":
                        samples.append((first, last - first, took - last, fresh))
                if by_length is None:
                    continue
                group = by_length.setdefault(key, Counter())
                group["starts"] += 1
                group["first_unknown"] += not first_known
                group["first_fast"] += first_known and first <= LIMIT_MS
                group["whole"] += whole
                group["fast"] += quick
                group["fresh_fast"] += fresh and quick
                group["history_fast"] += fresh and quick and at - history >= TEN_MIN
                group["history"] += at - history >= TEN_MIN
        if presence is not None:
            labels.append("in view" if presence else "world empty")
        for label in labels:
            c = sums[label]
            c["asked"] += 1
            c["missing"] += reply is None
            c["incomplete"] += reply is not None and not whole
            c["whole"] += whole
            c["new"] += fresh
            c["repeated"] += eligible and not fresh
            c["too_short"] += whole and not eligible
            c["in_time"] += quick
            c["both"] += fresh and quick
            c["first_ten_min"] += at - history < TEN_MIN
            c["unknown_clock"] += whole and not valid
            if phase:
                c[phase] += 1
            if valid:
                times[label].append(ms)
            if whole and claim is not None:
                c["says_present"] += claim
                c["says_empty"] += not claim
                c["comparable"] += presence is not None
                c["agrees"] += presence is claim
                c["empty_new_fast"] += not claim and fresh and quick
    return sums, times, counts


def report(sums, times, audit, kind):
    print("Unique requests in the first row. Diagnostics below overlap.")
    print("| window | asks | missing | incomplete | whole | fresh | repeat | short | <=2s | fresh and <=2s | p50 ms | p90 ms | presence agree / known | says empty | says present |")
    print("|---|" + "---:|" * 14)
    for label in [kind] + sorted(set(sums) - {kind}):
        c = sums[label]
        ordered = sorted(times[label])
        pct = [ordered[math.ceil(len(ordered)*p)-1] if ordered else "-" for p in (0.5, 0.9)]
        numbers = [c[k] for k in ("asked", "missing", "incomplete", "whole", "new", "repeated",
                                  "too_short", "in_time", "both")]
        print("", label, *numbers, *pct, f"{c['agrees']}/{c['comparable']}", c["says_empty"], c["says_present"], "", sep=" | ")
    print("Where the 2 s limit passed, by arrival of text at the lamp. Only whole, timed replies.")
    print("| window | timed | on time | late | before first text | between first and last | after last | unknown phase |")
    print("|---|" + "---:|" * 7)
    for label in [kind] + sorted(k for k in sums if k.startswith("frames ")):
        c = sums[label]
        late = len(times[label]) - c["in_time"]
        phases = [c[k] for k in ("before_first", "during_text", "after_last", "unknown_phase")]
        assert sum(phases) == late
        print("", label, len(times[label]), c["in_time"], late, *phases, "", sep=" | ")
    c = sums[kind]
    print("Asks within 10 min of history start", c["first_ten_min"], "whole with missing clock", c["unknown_clock"])
    if kind == "alone":
        print("Confirmed alone only, fresh and within 2s and explicitly empty", c["empty_new_fast"], "/", c["asked"])
    for key in ("invalid", "other_or_unknown_model", "duplicate_asks", "duplicate_replies"):
        print(key, audit[key])


def length_report(groups):
    print("First text can arrive even for a cut. Length covers the complete answer. Subtotals overlap.")
    print("| pictures | characters | starts | first unknown | first <=2s | whole | whole <=2s | fresh whole <=2s | fresh whole <=2s / starts after 10 min of same build |")
    print("|---|---|" + "---:|" * 7)
    for (frames, size), c in sorted(groups.items()):
        cells = [c[k] for k in ("starts", "first_unknown", "first_fast", "whole", "fast", "fresh_fast")]
        print("", frames, size, *cells, f"{c['history_fast']}/{c['history']}", "", sep=" | ")


def breakdown(samples):
    """Keep the observed time after first text. Never subtract from a later phase."""
    mean = [sum(column) / len(samples) for column in zip(*samples)]
    wait, stream, tail = mean[:3]
    actual = saved = capped = instant = still_late = 0
    for first, during, after, fresh in samples:
        rest = during + after
        actual += fresh and first + rest <= LIMIT_MS
        saved += fresh and max(0, first - 700) + rest <= LIMIT_MS
        capped += fresh and min(first, 300) + rest <= LIMIT_MS
        instant += fresh and rest <= LIMIT_MS
        still_late += rest > LIMIT_MS
    return wait, stream, tail, actual, saved, capped, instant, still_late


def phase_report(groups, starts):
    print("Whole replies with ordered timestamps only. Mean ms before, during and after text add to mean total.")
    print("Timing scenarios hold the rest of each reply fixed. Neither a speed prediction nor a truth check.")
    print("| pictures | characters | timed | before | during | after | total | fresh by 2s now | first up to 700ms sooner | first by 300ms | first at 0 | still late at 0, any freshness |")
    print("|---|---|" + "---:|" * 10)
    for (frames, size), samples in sorted(groups.items()):
        if not samples:
            continue
        wait, stream, tail, *counts = breakdown(samples)
        means = [f"{value:.1f}" for value in (wait, stream, tail, wait + stream + tail)]
        print("", frames, size, len(samples), *means, *counts, "", sep=" | ")
    print("Starts without complete phase times", starts - len(groups.get(("all", "all"), [])), "of", starts)


def test():
    import contextlib
    import gzip
    import io
    import json
    import pathlib
    import tempfile

    def sample(i, at, thought, people="nobody", ms=2000, ended="whole", open_now=False):
        base = {"at_ms": at, "id": str(i), "by": "stream"}
        world = {"people_in_view": 0, "here": {"someone": False}, "conversation_open": open_now}
        text = f"the people: {people}\nthought: {thought}\nactions: none"
        return [
            dict(base, what="facts", words={"world": world}),
            dict(base, what="asked", facts={"model": "Qwen (llm)", "cause": "clock", "round": 1, "pictures": [1]}),
            dict(base, at_ms=at+ms, what="answered", facts={"round": 1, "ended": ended, "took_ms": ms},
                 words={"text": text}),
        ]

    start = timestamp("2026-12-29", "23:58")
    end = timestamp("2026-12-29", "24:00")
    assert end == timestamp("2026-12-30", "00:00")
    rows = sample(0, start-TEN_MIN, "yellow paper boats")
    rows += sample(1, start, "paper boats yellow", open_now=True)
    rows += sample(2, start+5000, "private text sample", "two visitors", 2001)
    rows += sample(3, start+9000, "other words", ended="failed")
    rows += sample(4, start+11000, "nothing more")[:2]
    rows += sample(5, start+14000, "a")
    rows += sample(6, end-1, "green clock face")
    rows += sample(7, end, "not in window")
    rows += sample(8, start+40000, "wrong model")
    rows[-2]["facts"]["model"] = "other"
    rows += sample(9, start+42000, "wrong cause")
    rows[-2]["facts"]["cause"] = "side"
    rows += sample(10, start+44000, "second round")
    rows[-2]["facts"]["round"] = 2
    rows += sample(1, start, "paper boats yellow", open_now=True)
    with tempfile.TemporaryDirectory() as folder:
        with gzip.open(pathlib.Path(folder, "day.fixture.jsonl.gz"), "wt") as out:
            for row in reversed(rows):
                print(json.dumps(row), file=out)
        sums, times, audit = measure(records(folder), start, end, start-TEN_MIN, "alone")
    line = sums["alone"]
    assert (line["asked"], line["whole"], line["incomplete"], line["missing"]) == (6, 4, 1, 1)
    assert (line["new"], line["repeated"], line["too_short"]) == (2, 1, 1)
    assert (line["in_time"], line["both"], line["empty_new_fast"]) == (3, 1, 1)
    assert (line["agrees"], line["comparable"]) == (3, 4)
    assert sums["first after open talk"]["asked"] == 1
    assert audit["other_or_unknown_model"] == audit["duplicate_asks"] == audit["duplicate_replies"] == 1
    stream = io.StringIO()
    with contextlib.redirect_stdout(stream):
        report(sums, times, audit, "alone")
    for forbidden in ("private text sample", "two visitors", "day.fixture"):
        assert forbidden not in stream.getvalue()
    assert measure([], start, end, start, "night")[0]["night"]["asked"] == 0
    # An adjacent build must not seed the comparison, even with the same words.
    recent = sample(0, start - 1, "yellow paper boats") + sample(1, start, "paper boats yellow")
    assert measure(recent, start, end, start, "alone")[0]["alone"]["new"] == 1
    assert measure(recent, start, end, start-TEN_MIN, "alone")[0]["alone"]["new"] == 0
    # At exactly the limit the stamp has arrived. Missing or inconsistent
    # piece times must not be blamed on the model, even for a late reply.
    cases = [(2000, 2000, 2000), (2001, 2001, 2100), (2000, 2001, 2100),
             (500, 2000, 2001), (None, 2001, 2100), (2001, 500, 2100), (0, 3000, 2100)]
    rows = []
    for i, (first, last, took) in enumerate(cases):
        step = sample(i, start + i*5000, "purple oranges", ms=took)
        step[1]["facts"]["pictures"] = [1] * i
        step[2]["facts"].update(first_ms=first, last_ms=last)
        rows.extend(step)
    sums, _, _ = measure(reversed(rows), start, end, start-TEN_MIN, "night")
    c = sums["night"]
    assert (c["in_time"], c["before_first"], c["during_text"], c["after_last"], c["unknown_phase"]) == (1, 1, 1, 1, 3)
    assert sums["frames 0"]["in_time"] == sums["frames 1-2"]["before_first"] == sums["frames 3+"]["after_last"] == 1
    cut = (start, start+5000)
    night, _, audit = measure(rows, start, end, start-TEN_MIN, "night", exclude=cut)
    assert night["night"]["asked"] == night["night"]["repeated"] == 6 and audit["excluded"] == 1
    assert night["night"]["asked"] + measure(rows, *cut, start-TEN_MIN, "alone")[0]["alone"]["asked"] == 7
    # A two-second first piece counts even if the remainder is cut.
    assert timestamp("2026-12-29", "23:58:04") == start + 4000
    assert timestamp("2026-12-30", "16:50:04") - timestamp("2026-12-30", "15:50:04") == 3_600_000
    rows = []
    for i, length in enumerate((199, 200, 399, 400, 599, 600)):
        step = sample(i, start + 5000*i, "private blue vase")
        step[2]["words"]["text"] = step[2]["words"]["text"].ljust(length, "é")
        step[2]["facts"].update(first_ms=2000, last_ms=2000)
        rows.extend(step)
    partial = sample(7, start+40000, "private green leaf", ms=3000, ended="cut")
    partial[2]["facts"].update(first_ms=500)
    rows.extend(partial)
    rows.extend(sample(8, end-1, "private missing")[:2])
    rows.extend(sample(9, end, "excluded by the end"))
    rows.extend(sample(0, start, "private blue vase"))
    groups = {}
    measured = measure(rows, start, end, start-TEN_MIN+5000, "all", by_length=groups)
    assert measured == measure(rows, start, end, start-TEN_MIN+5000, "all")
    assert [groups["1-2", size]["starts"] for size in
            ("1-199", "200-399", "400-599", "600+", "incomplete", "missing")] == [1, 2, 2, 1, 1, 1]
    total = groups["all", "all"]
    assert total == groups["1-2", "all"]
    assert (total["starts"], total["first_unknown"], total["first_fast"], total["whole"],
            total["fast"], total["fresh_fast"], total["history_fast"], total["history"]) == (8, 1, 7, 6, 6, 1, 0, 7)
    stream = io.StringIO()
    with contextlib.redirect_stdout(stream):
        length_report(groups)
    assert "private" not in stream.getvalue()
    # Two replies just reach the limit in the two different scenarios.
    # A cut and a reversed stamp never contribute to a hypothetical pass.
    rows = []
    for i, (first, last, took) in enumerate([(800, 2500, 2700), (1300, 2900, 3000),
                                            (2100, 4101, 4101), (1200, 500, 1600)]):
        step = sample(i, start+i*5000, ["yellow paper", "purple grass", "green trees", "blue bell"][i], ms=took)
        step[2]["facts"].update(first_ms=first, last_ms=last)
        rows.extend(step)
    phases = {}
    measure(rows + partial, start, end, start-TEN_MIN, "all", phases=phases)
    known = phases["all", "all"]
    assert len(known) == 3
    means_and_counts = breakdown(known)
    assert round(sum(means_and_counts[:3]) * 3) == 9801
    assert means_and_counts[3:] == (0, 1, 1, 2, 1), means_and_counts
    assert breakdown([(1500, 1999, 1, False)])[3:] == (0, 0, 0, 0, 0)
    stream = io.StringIO()
    with contextlib.redirect_stdout(stream):
        phase_report(phases, 5)
    assert "2 of 5" in stream.getvalue() and "yellow paper" not in stream.getvalue()
    print("D4 fixture checks passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("record", nargs="+")
    parser.add_argument("--day", required=True)
    parser.add_argument("--from", dest="start", required=True)
    parser.add_argument("--to", required=True)
    parser.add_argument("--kind", choices=KINDS, default="all")
    parser.add_argument("--history-from", help="earliest time to use from the same build that day")
    parser.add_argument("--exclude", nargs=2, metavar=("START", "END"), help="omit asks in [START, END), HH:MM")
    parser.add_argument("--by-length", action="store_true", help="split timing by pictures and complete reply length")
    parser.add_argument("--phases", action="store_true", help="show the three mean delays and first-text scenarios")
    args = parser.parse_args()
    start, end = timestamp(args.day, args.start), timestamp(args.day, args.to)
    if end <= start:
        parser.error("Give a positive interval on one day. Use 24:00 for midnight.")
    exclude = None
    if args.exclude:
        exclude = tuple(timestamp(args.day, t) for t in args.exclude)
        if not start <= exclude[0] < exclude[1] <= end:
            parser.error("The omitted interval must be inside this window.")
    history = start - TEN_MIN
    if args.history_from:
        history = max(history, timestamp(args.day, args.history_from))
        if history > start:
            parser.error("History cannot begin after the count.")
    rows = (row for folder in args.record for row in records(folder))
    groups = {} if args.by_length else None
    phases = {} if args.phases else None
    sums, times, audit = measure(rows, start, end, history, args.kind, exclude, groups, phases)
    print(args.day, args.start, args.to, "UTC+7")
    if exclude:
        print("Excluded from totals", *args.exclude, "asks", audit["excluded"])
    report(sums, times, audit, args.kind)
    if groups:
        length_report(groups)
    if phases:
        phase_report(phases, sums[args.kind]["asked"])
    if not sums[args.kind]["asked"]:
        raise SystemExit("No Qwen stream requests in this window. No score.")


if __name__ == "__main__":
    import sys
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        try:
            main()
        except (OSError, ValueError):
            raise SystemExit("Check record and clocks. No score.") from None
