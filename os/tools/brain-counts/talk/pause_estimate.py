"""python3 -B pause_estimate.py RUNDIR [RUNDIR ...]

On the recorder, read compact bus.jsonl (at in ms). No audio or model.
For each spoken pause with person_pending, measure from the first words
to the message releasing the question about whom the speaker addressed.
These are bus arrival intervals, not model latency. A pause superseded
before the result is not a wait for the next speaker or pause. No flag
on older builds means no measurements, never a measured zero.
"""
import json
import math
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import median


def events(path):
    with (Path(path) / "bus.jsonl").open(encoding="utf8", errors="replace") as stream:
        for line in stream:
            if '"hearing/line"' not in line and '"hearing/turn"' not in line:
                continue
            try:
                row = json.loads(line)
            except ValueError:
                yield None, None, None
                continue
            if isinstance(row, dict) and row.get("t") in ("hearing/line", "hearing/turn"):
                yield row.get("at"), row["t"], row.get("b")


def measure(rows):
    waiting, seen, ended = {}, set(), set()
    counts, elapsed = Counter(), defaultdict(list)

    def release(line, at, why):
        _, start = waiting.pop(line)
        if at < start:
            counts["clock reversed"] += 1
        else:
            elapsed[why].append(at - start)

    for at, topic, body in rows:
        if not isinstance(body, dict) or not body.get("line") or not isinstance(at, (int, float)):
            counts["malformed"] += 1
            continue
        line = body["line"]
        if topic == "hearing/turn":
            if body.get("state") == "resumed" and waiting.pop(line, None):
                counts["resumed"] += 1
            continue
        if body.get("since_name") or line in ended:
            continue
        scored = body.get("person_sure") is not None
        if body.get("final"):
            ended.add(line)
            if line in waiting:
                release(line, at, "final with score" if scored else "final without score")
            continue
        until = body.get("until_us")
        if until is None:
            continue
        pending = (body.get("sound") or {}).get("person_pending", False)
        key = line, until
        if key in seen:
            if line in waiting and waiting[line][0] == until and not pending:
                release(line, at, "estimate" if scored else "no estimate")
            continue
        if waiting.pop(line, None):
            counts["superseded"] += 1
        if not (body.get("words") or "").strip():
            continue
        seen.add(key)
        if pending:
            counts["pending"] += 1
            waiting[line] = until, at
        elif scored:
            counts["available at pause"] += 1
        else:
            counts["no score or flag"] += 1
    counts["incomplete"] = len(waiting)
    return counts, elapsed


def report(counts, elapsed):
    print("  " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    all_times = [ms for group in elapsed.values() for ms in group]
    if not all_times:
        print("  no completed pending pauses observed")
        return
    for name, times in [*sorted(elapsed.items()), ("all releases", all_times)]:
        p90 = sorted(times)[math.ceil(.90 * len(times)) - 1]
        print(f"  {name}: n={len(times)} median={median(times):g} p90={p90:g} max={max(times):g} ms")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    for index, folder in enumerate(sys.argv[1:], 1):
        print(f"run {index}")
        report(*measure(events(folder)))
