"""distinct_calls.py k2-namelook72 t1228-short

Audit overlapping positives from check_calls.py. Use every playback, even a
follow-up without the name. A candidate needs a direct answer to its own ID.
Compare the first observed turn/reading with the adjacent playback times.
These are observation times, not acoustic onset. A lack of separate evidence
calls for inspection, never an automatic subtraction. No words or raw IDs.
"""
import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

from answer24 import full_bus, link
from check_calls import DIRECT, case_plays, plays
from soft_call import packed, read_stream


def timeline(case, bus):
    first, speaking, replies = {}, set(), defaultdict(set)
    for e in sorted(case["events"], key=lambda r: r["at"]):
        body, topic = e.get("b") or {}, e["t"]
        key = body.get("line")
        if key and topic in ("hearing/turn", "hearing/line"):
            first.setdefault(key, e["at"])
            if topic == "hearing/turn" and body.get("state") == "speaking":
                speaking.add(key)
        for line, state in link(topic, body):
            if state in DIRECT:
                replies[line].add(state)
    for key in first:
        for _, state in bus.get(key, []):
            if state in DIRECT:
                replies[key].add(state)
    return first, speaking, replies


def examine(case, number, owners, bus, used):
    rows = list(case_plays(case, number))
    starts = [s["from"] for s in case["said"]]
    if any(a["to"] > b["from"] for a, b in zip(case["said"], case["said"][1:])):
        raise ValueError("Overlapping or unordered playback times")
    first, speaking, replies = timeline(case, bus)
    for (_, j), called, ids, positives, text, start, _ in rows:
        shared = {key for key in positives if owners[key] > 1}
        if not called or not shared:
            continue
        kind = "overlap" if positives == shared else "mixed"
        stop = starts[j] if j < len(starts) else float("inf")
        eligible = {k for k in ids & text if start <= first[k] < stop}
        answered = {k for k in eligible if replies[k]}
        if len(eligible) == 1 and answered:
            key, = answered
            if key in used:
                raise ValueError("Answered ID reused across cases")
            used.add(key)
            status = "turn" if key in speaking else "reading"
        elif answered:
            status = "multiple-text"
        else:
            status = "no-separate-answer"
        # Relative times expose a reply borrowed from a later or earlier input.
        trail = []
        for key in sorted(ids, key=lambda k: first[k]):
            state = "+".join(sorted(replies[key])) or "-"
            marker = "T" if key in speaking else "L"
            trail.append(f"{first[key]-start:+}{marker}{'w' if key in text else '_'}={state}")
        yield kind, status, f"{number}.{j}", starts[j]-start if j < len(starts) else "-", trail


def audit(path, index):
    owners = Counter(key for _, _, ids, *_ in plays(path) for key in ids)
    bus, _ = full_bus(path)
    used, counts = set(), Counter()
    with read_stream(packed(path / "cases.jsonl")) as stream:
        for i, raw in enumerate(stream, 1):
            for kind, status, pos, gap, trail in examine(json.loads(raw), i, owners, bus, used):
                print(f"{index}.{pos}", kind, status, "next", gap, *trail)
                counts[kind] += 1
                counts[status] += 1
    print("list", index, dict(counts))
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path, nargs="+")
    args = parser.parse_args()
    if len({p.resolve() for p in args.runs}) != len(args.runs):
        parser.error("Duplicate list")
    print("list.case.play | next and first observation in ms from play | T speaking turn, L reading only, w words")
    total = Counter()
    for n, path in enumerate(args.runs, 1):
        total.update(audit(path, n))
    print("total", dict(total))
    if (total["overlap"], total["mixed"]) != (22, 25):
        print("Different sample. Do not use to revise 300/311.")
