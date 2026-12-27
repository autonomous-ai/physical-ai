"""Count speech report delays and World age error from bus.jsonl runs.

python3 played_age.py RUN [RUN ...]   (RUN is a directory or bus.jsonl[.gz])
Output contains only counts and times. Each run starts an independent clock.
Report delays use the same estimated Mac-to-lamp offset as chain.py.
World ages and the speaker interval itself use the lamp's own clock.
"""

import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
import gzip
import json
from math import ceil
from pathlib import Path


def count(path, samples, totals):
    if path.is_dir():
        plain = path / "bus.jsonl"
        path = plain if plain.is_file() else path / "bus.jsonl.gz"
    opener = gzip.open if path.suffix == ".gz" else open
    stretches = defaultdict(list)
    lines = {}
    ages = []
    offsets = []
    anchors = ('act/request', 'act/turns', 'act/progress', 'call/verdict')
    wanted = tuple(f'"{t}"' for t in (*anchors, 'speaker/played', 'voice/line', 'world/state'))
    with opener(path, "rt", encoding="utf-8", errors="replace") as data:
        for raw in data:
            if not any(t in raw for t in wanted):
                continue
            try:
                event = json.loads(raw)
                topic, at, body = event["t"], event["at"], event["b"]
                if topic in anchors and body.get("at_us"):
                    offsets.append(at * 1000 - body["at_us"])
                elif topic == "speaker/played" and body.get("of") and body["to"] > body["from"]:
                    if body["end_us"] > body["start_us"]:
                        stretches[body["of"]].append((body["end_us"], at))
                elif topic == "voice/line" and body.get("ask") and body.get("text", "").strip():
                    lines[body["ask"]] = at
                elif topic == "world/state" and body.get("lamp_last_spoke_ms_ago") is not None:
                    ages.append((body["at_ms"] * 1000, body["lamp_last_spoke_ms_ago"]))
            except (ValueError, KeyError, TypeError, AttributeError):
                totals["unreadable"] += 1

    totals["runs"] += 1
    if not offsets:
        totals["skipped without a clock anchor"] += 1
        return
    # Same convention as tools/brain-v3-acceptance/chain.py, per recording.
    # 'at' is when the Mac saw the message, in Unix milliseconds.
    offsets.sort()
    apart = offsets[len(offsets) // 20]
    ages.sort()
    spoken = sorted((max(blocks), ask) for ask, blocks in stretches.items() if ask in lines)
    totals["spoken asks"] += len(spoken)
    totals["worded asks without samples"] += len(lines.keys() - stretches.keys())
    for i, ((end, reported), ask) in enumerate(spoken):
        for stop, at in stretches[ask]:
            samples["estimated sample report minus end (us)"].append(at * 1000 - apart - stop)
        samples["estimated final report minus end (us)"].append(reported * 1000 - apart - end)
        # First snapshot after both matching messages, before another spoken
        # ask has ended. Zero age may mean still speaking, so skip it.
        start = bisect_left(ages, (max(end, max(reported, lines[ask]) * 1000 - apart),))
        until = spoken[i + 1][0][0] if i + 1 < len(spoken) else None
        for j in range(start, len(ages)):
            stamp, age = ages[j]
            if until is not None and stamp >= until:
                break
            if age > 0:
                samples["elapsed minus World age (ms)"].append((stamp - end) // 1000 - age)
                break


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    args = parser.parse_args()
    samples, totals = defaultdict(list), Counter()
    for path in args.runs:
        count(path, samples, totals)
    for name, total in sorted(totals.items()):
        print(name, total)
    for name, values in samples.items():
        values.sort()
        n = len(values)
        print(name, "n", n, "positive", sum(v > 0 for v in values),
              "min", values[0], "p50", values[ceil(n / 2) - 1],
              "p90", values[ceil(n * 0.9) - 1], "max", values[-1])


if __name__ == "__main__":
    main()
