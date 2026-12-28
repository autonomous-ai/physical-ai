"""pair_trace.py k2-namelook72

Show the three ambiguous pairs from print 2480, without words or raw IDs.
Each label represents one heard line. A and B are the two played requests.
The two fractions count distinct words from each request absent from the
other, found in a single reading. They are diagnostic, never a verdict.
"""
import argparse
import json
from collections import defaultdict
from pathlib import Path

from answer24 import full_bus, link
from check_calls import case_plays
from soft_call import normal, packed, read_stream, unpack

CASES = {12: "lo-kar-7", 14: "lo-dan-3", 24: "lo-dan-1"}


def trace_pair(number, case, bus, extra=()):
    a, b = case["said"]
    start, second = a["from"], b["from"]
    if not start < a["to"] <= second < b["to"]:
        raise ValueError("Invalid playback order")
    print(number, "A 0", a["to"] - start, "B", second - start, b["to"] - start)
    wa, wb = (set(normal(p["words"]).split()) for p in (a, b))
    frames, outcomes = defaultdict(list), defaultdict(set)
    (left, right) = list(case_plays(case, number))
    for event in [*case["events"], *extra]:
        at, topic, body = event["at"], event["t"], event.get("b") or {}
        if topic in ("hearing/turn", "hearing/line") and body.get("line"):
            frames[body["line"]].append((at, topic, body))
        for key, value in link(topic, body):
            if key:
                outcomes[key].add((at, value))
    for key in frames.keys() | outcomes.keys():
        outcomes[key].update(bus.get(key, []))

    def earliest(key):
        return min([e[0] for e in frames[key]] + [t for t, _ in outcomes[key]])

    for i, key in enumerate(sorted(outcomes, key=earliest), 1):
        candidate = "".join(label for label, row in zip("AB", (left, right)) if key in row[3])
        updates = []
        for at, topic, body in sorted(frames[key], key=lambda e: e[0]):
            if topic == "hearing/turn":
                if body.get("state") == "speaking" and not any(x.startswith("T") for x in updates):
                    updates.append(f"T{at-start:+}")
                continue
            words = set(normal(body.get("words")).split())
            matches = [f"{len(words & side)}/{len(side)}" for side in (wa-wb, wb-wa)]
            flag = "F" if body.get("final") else "L"
            updates.append(f"{flag}{at-start:+}=" + ",".join(matches))
        changes = [f"{state}{t-start:+}" for t, state in sorted(outcomes[key])]
        print("line", i, "credited", candidate or "-", *updates, "|", *changes)


def show(path):
    bus, counts = full_bus(path)
    print("ms from A. T first speaking, L reading, F final. Matches A,B. Bus records", dict(counts))
    targets = {}
    with read_stream(packed(path / "cases.jsonl")) as stream:
        for number, text in enumerate(stream, 1):
            if number not in CASES:
                continue
            case = json.loads(text)
            if case["id"] != CASES[number]:
                raise ValueError("Order differs from k2-namelook72")
            targets[number] = case
    if targets.keys() != CASES.keys():
        raise ValueError("Incomplete list")

    # Add any ID that the case recorder missed altogether. Leave the original
    # credit calculation untouched. The bus and list use the same Mac clock.
    windows = {n: (c["said"][0]["from"], max(e["at"] for e in c["events"]))
               for n, c in targets.items()}
    seen = {n: {(e["t"], (e.get("b") or {}).get("line"), e["at"]) for e in c["events"]
                if e["t"] in ("hearing/line", "hearing/turn")} for n, c in targets.items()}
    extra = defaultdict(list)
    with read_stream(packed(path / "bus.jsonl")) as stream:
        for text in stream:
            if "hearing/line" not in text and "hearing/turn" not in text:
                continue
            row = json.loads(text)
            if "t" not in row and "header" not in row:
                continue
            event = unpack(row)
            if not event:
                continue
            at, topic, body = event
            if topic not in ("hearing/line", "hearing/turn") or not isinstance(body, dict):
                continue
            for n, (lo, hi) in windows.items():
                if lo <= at <= hi and (topic, body.get("line"), at) not in seen[n]:
                    extra[n].append(dict(at=at, t=topic, b=body))
    for n, case in targets.items():
        print("additional bus events", len(extra[n]))
        trace_pair(n, case, bus, extra[n])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    show(parser.parse_args().run)
