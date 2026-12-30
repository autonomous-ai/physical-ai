#!/usr/bin/env python3
"""How much of each Qwen thought starts like the one just before it? #13196.

python3 -B prefix_gap.py RECORD --from 2026-12-30T14:40 --to 2026-12-30T15:35

One build per folder, ICT [from,to). Include one earlier thought if available.
Offline. Aggregate characters only, including the newest message. Respect
message boundaries. A character match measures neither token reuse nor speed.
Gaps run from the preceding whole reply's end to this start (as in first_repeat).
Keep abandoned requests in the sequence, never reach across a missing page.
"""
import argparse
from collections import Counter, defaultdict

from picture_meter import records, time_ms
from where_it_changes import same, with_me

BANDS = ("0–4", ">4 and <10", "10", ">10–15", ">15–20", ">20–30", ">30", "unknown")


def band(at, previous, finish):
    if previous is None or finish is None or not previous <= finish <= at:
        return "unknown"
    # Keep exactly 10 s separate so both the original ≤10 s cutoff and
    # Brain Loop's <10 / 10–30 / >30 comparison can be read from one pass.
    return BANDS[sum(at - finish > ms for ms in (4000, 9999, 10000, 15000, 20000, 30000))]


def picture(facts):
    if facts.get("pictures") or (facts.get("pictures_kb") or 0) > 0:
        return "picture"
    return "text" if facts.get("pictures") == [] else "unknown"


def read(folder, start, end):
    if start >= end:
        raise ValueError("Empty time window")
    audit, asks, ends, parts = Counter(), {}, {}, {}
    first_at, last_at = end, start
    for row in records(folder, audit):
        if row.get("what") == "part":
            if isinstance(row.get("is"), str) and isinstance(row.get("text"), str):
                parts[row["is"]] = row["text"]
            continue
        at = row["at_ms"]
        first_at, last_at = min(first_at, at), max(last_at, at)
        if row.get("by") != "stream" or at >= end:
            continue
        facts, key = row.get("facts") or {}, row.get("id")
        if not key or facts.get("round", 1) != 1:
            continue
        if row.get("what") == "answered":
            value = at if facts.get("ended") == "whole" else None
            if ends.setdefault(key, value) != value:
                ends[key] = None
                audit["conflicts"] += 1
        elif (row.get("what") == "asked" and facts.get("cause") in ("clock", "change")
              and "qwen" in str(facts.get("model")).lower()):
            value = (at, picture(facts), with_me.of(row, "words", "messages") or [])
            if asks.setdefault(key, value) != value:
                audit["conflicts"] += 1
    if first_at > start or last_at < end:
        audit["unverified edges"] += 1

    groups = defaultdict(Counter)
    prev_at = finish = before = prev_kind = None
    for key, (at, kind, messages) in sorted(asks.items(), key=lambda pair: pair[1][0]):
        page = [with_me.told(m.get("content"), parts) for m in messages]
        if (len(page) < 2 or not all(isinstance(s, str) for s in page)
                or [m.get("role") for m in messages] != ["system"] + ["user"] * (len(page) - 1)):
            page = None
        if at >= start:
            count = groups[band(at, prev_at, finish), kind]
            count["starts"] += 1
            if page is not None:
                count["letters"] += sum(map(len, page))
            else:
                audit["missing pages"] += 1
            if before is not None and page is not None and prev_at < at:
                count["pairs"] += 1
                # same() leaves the newest message out. Append a sentinel to
                # include the moment, as its words precede any pictures.
                shared = same([*page, ""], before)[0]
                count["prefix"] += shared
                if kind == prev_kind == "text":
                    count["text_pair_prefix"] += shared
            elif prev_at == at:
                audit["equal times"] += 1
        prev_at, finish, before, prev_kind = at, ends.get(key), page, kind
    return groups, audit


def tell(groups, audit):
    print("Previous whole reply to next start, seconds. Text match only, no cache or token inference.")
    print("Audit", dict(audit))
    print("| gap | current | starts | compared | characters | common beginning |")
    print("|---|---|---:|---:|---:|---:|")
    total = Counter()
    for gap in BANDS:
        for kind in ("text", "picture", "unknown"):
            row = groups.get((gap, kind))
            if row:
                total.update(row)
                print(f"| {gap} | {kind} | {row['starts']} | {row['pairs']} | {row['letters']} | {row['prefix']} |")
    print(f"All starts {total['starts']}, pairs {total['pairs']}, characters {total['letters']}, common {total['prefix']}.")
    if audit or total["pairs"] < 100 or not total["letters"]:
        print("Incomplete or under 100 pairs. No percentage.")
        return
    print("| idle seconds | starts | share of starts | common / text within group |")
    print("|---|---:|---:|---:|")
    for label, bands in (("<10", BANDS[:2]), ("10–30", BANDS[2:6]), (">30", BANDS[6:7]), ("unknown", BANDS[7:])):
        group = Counter()
        for (gap, _), counts in groups.items():
            if gap in bands:
                group.update(counts)
        share = f"{group['prefix'] / group['letters']:.2%}" if group["letters"] else "–"
        print(f"| {label} | {group['starts']} | {group['starts'] / total['starts']:.2%} | {share} |")
    print("Common characters / all input characters. Unpaired starts contribute zero matches.")
    print("| gap cutoff | all pairs | both requests text only |")
    print("|---|---:|---:|")
    for n, label in enumerate(("≤4 s", None, "≤10 s", "≤15 s", "≤20 s", "≤30 s", "All timed", "All including unknown")):
        if label is None:
            continue
        allowed = BANDS[:n + 1]
        shared = sum(c["prefix"] for (gap, _), c in groups.items() if gap in allowed)
        text_only = sum(c["text_pair_prefix"] for (gap, _), c in groups.items() if gap in allowed)
        print(f"| {label} | {shared / total['letters']:.2%} | {text_only / total['letters']:.2%} |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder")
    parser.add_argument("--from", dest="start", type=time_ms, required=True)
    parser.add_argument("--to", dest="end", type=time_ms, required=True)
    args = parser.parse_args()
    tell(*read(args.folder, args.start, args.end))
