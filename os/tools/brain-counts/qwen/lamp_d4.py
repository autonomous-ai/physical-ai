#!/usr/bin/env python3
"""D4. Count Qwen thoughts written by the real lamp, offline, without printing content.

    python3 -B lamp_d4.py RECORD --day 2026-12-29 --from 19:33 --to 23:59
    python3 -B lamp_d4.py RECORD --day 2026-12-30 --from 00:00 --to 04:00 --kind night
    python3 -B lamp_d4.py --test

Use one lamp and build per run. Give --kind only for an independently known
interval. --history-from limits the ten-minute lookback at a build change.
The interval includes its start and excludes its end. Files can overlap.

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

from what_it_sees import TEN_MIN, alike, bag, field, somebody, with_me

KINDS = ("work", "alone", "picture", "talk", "arrival", "after-talk", "night")
EMPTY = re.compile(r"\b(no one|nobody|no people|no person|none|empty room)\b", re.I)


def timestamp(day, clock):
    date = datetime.strptime(day, "%Y-%m-%d").replace(tzinfo=with_me.ZONE)
    if clock == "24:00":
        date += timedelta(days=1)
    else:
        time = datetime.strptime(clock, "%H:%M")
        date = date.replace(hour=time.hour, minute=time.minute)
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
            replies[key] = (whole, bag(field(text, "thought")), claim, duration, at)
    for key, (at, pictures, cause) in sorted(requests.items(), key=lambda x: x[1][0]):
        presence, talking = worlds.get(key, (None, None))
        yield at, pictures, cause, presence, talking, replies.get(key)


def measure(rows, start, end, history, kind):
    sums, times = defaultdict(Counter), defaultdict(list)
    past = deque()
    was_open = None
    counts = Counter()
    for at, pictures, cause, presence, talking, reply in read(rows, start, end, history, counts):
        after = was_open is True and talking is False
        was_open = talking
        whole, words, claim, ms, replied = reply or (False, set(), None, None, None)
        while past and at - past[0][0] > TEN_MIN:
            past.popleft()
        eligible = whole and len(words) >= 2
        fresh = eligible and not any(alike(words, earlier) for _, earlier in past)
        if eligible:
            past.append((at, words))
        if at < start:
            continue
        if ms is None and replied is not None:
            ms = replied - at
        valid = whole and isinstance(ms, int) and ms >= 0
        quick = valid and ms <= 2_000
        labels = [kind, cause]
        if after:
            labels.append("first after open talk")
        if pictures is not None:
            labels.append("frames 0" if not pictures else "frames 1-2" if pictures <= 2 else "frames 3+")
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
    c = sums[kind]
    print("Asks within 10 min of history start", c["first_ten_min"], "whole with missing clock", c["unknown_clock"])
    if kind == "alone":
        print("Confirmed alone only, fresh and within 2s and explicitly empty", c["empty_new_fast"], "/", c["asked"])
    for key in ("invalid", "other_or_unknown_model", "duplicate_asks", "duplicate_replies"):
        print(key, audit[key])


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
        sums, times, audit = measure(with_me.rows(folder), start, end, start-TEN_MIN, "alone")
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
    print("D4 fixture checks passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("record", nargs="+")
    parser.add_argument("--day", required=True)
    parser.add_argument("--from", dest="start", required=True)
    parser.add_argument("--to", required=True)
    parser.add_argument("--kind", choices=KINDS, default="all")
    parser.add_argument("--history-from", help="earliest time to use from the same build that day")
    args = parser.parse_args()
    start, end = timestamp(args.day, args.start), timestamp(args.day, args.to)
    if end <= start:
        parser.error("Give a positive interval on one day. Use 24:00 for midnight.")
    history = start - TEN_MIN
    if args.history_from:
        history = max(history, timestamp(args.day, args.history_from))
        if history > start:
            parser.error("History cannot begin after the count.")
    rows = (row for folder in args.record for row in with_me.rows(folder))
    sums, times, audit = measure(rows, start, end, history, args.kind)
    print(args.day, args.start, args.to, "UTC+7")
    report(sums, times, audit, args.kind)
    if not sums[args.kind]["asked"]:
        raise SystemExit("No Qwen stream requests in this window. No score.")


if __name__ == "__main__":
    import sys
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        main()
