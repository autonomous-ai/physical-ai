"""check_calls.py RUN ...   Audit hear-m2's called.py (79f7f5820b) with full list logs.

Pass the original awake runs only. Never combine IDs across recordings. The
case baseline deliberately uses the same input prefix, windows and decision
fields as called.py. A window is not an attribution: flag positive IDs in
more than one input, including inputs not in the denominator. Do not count
those as independent rescues. Print list/case/play ordinals, no raw IDs.
"""
import argparse
import json
import re
from collections import Counter
from pathlib import Path

from answer24 import full_bus
from soft_call import packed, read_stream

DIRECT = {"said", "whole", "cut", "acted", "played", "interrupted"}


def plays(path):
    with read_stream(packed(path / "cases.jsonl")) as stream:
        for i, raw in enumerate(stream, 1):
            case = json.loads(raw)
            events = case["events"]
            first, text, decisions = {}, set(), set()
            for e in events:
                b = e.get("b") or {}
                if e["t"] == "hearing/line" and b.get("line"):
                    line = b["line"]
                    first[line] = min(first.get(line, e["at"]), e["at"])
                    if b.get("words"):
                        text.add(line)
                if e["t"] == "mind/decision" and (b.get("said") or b.get("acts")):
                    decisions.add(b.get("cause_id"))
            for j, s in enumerate(case["said"], 1):
                words = re.sub(r"\[\[.*?\]\]", " ", s.get("words") or "")
                called = bool(re.match(r"\W*hey,? lamp\b", words, re.I))
                start, end = s["from"], s["to"]
                ids = {line for line, t in first.items() if start - 300 < t < end + 6000}
                yield (i, j), called, ids, ids & decisions, ids & text, start, max(
                    (e["at"] for e in events), default=end)


def audit(path, ordinal):
    rows = list(plays(path))
    owners = Counter(line for _, _, ids, *_ in rows for line in ids)
    inspect = any(called and (not positives or any(owners[k] > 1 for k in positives))
                  for _, called, _, positives, *_ in rows)
    has_bus = inspect and packed(path / "bus.jsonl").exists()
    index, counts = full_bus(path) if has_bus else ({}, {})
    result = Counter()
    for (case, play), called, ids, positives, text, start, until in rows:
        if not called:
            continue
        result["calls"] += 1
        result["baseline"] += bool(positives)
        if positives and all(owners[k] == 1 for k in positives):
            continue
        events = [(at, item, line) for line in ids for at, item in index.get(line, [])
                  if at > start - 300]
        events.sort(key=lambda e: e[0])
        answers = [(at, k) for at, v, k in events if v in DIRECT]
        if positives:
            state = "overlap-positive" if all(owners[k] > 1 for k in positives) else "mixed-positive"
        elif not ids:
            state = "no-line"
        elif not has_bus:
            state = "no-bus"
        elif answers:
            linked = {k for _, k in answers}
            if any(owners[k] > 1 for k in linked):
                state = "overlap-answer"
            elif len(linked) != 1 or text != linked:
                state = "check-split"
            elif answers[0][0] > until:
                state = "later"
            else:
                state = "bus-only"
        elif any(v == "shared" for _, v, _ in events):
            state = "shared"
        elif not counts.get("mind/decision") or not counts.get("voice/line"):
            state = "coverage-unknown"
        else:
            state = "no-direct-record"
        result[state] += 1
        print(f"{ordinal}.{case}.{play}", state, "lines", len(ids), "with-text", len(text),
              "bus", ",".join(v for _, v, _ in events) or "-")
    if result["calls"]:
        print("list", ordinal, dict(result))
    return result


def run(paths):
    if len({p.resolve() for p in paths}) != len(paths):
        raise ValueError("Duplicate list")
    total = Counter()
    for i, path in enumerate(paths, 1):
        total.update(audit(path, i))
    print("total", dict(total))
    if (total["calls"], total["baseline"]) != (311, 298):
        print("Different sample. Do not adjust the 298 of 311 count.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    run(parser.parse_args().runs)
