"""What the lamp's world really told around the moments of own_rows.py: which events, in which order, how far apart.

    python3 -I real_events.py REC [REC ...]      REC: a `pai-bus record` folder or file with world/events in it

Prints names, counts and seconds, and no word anybody said. The six steps of a row last 18 s: so for each kind that
begins a row it shows the likeliest runs of events of the 18 s after it, when none of its kind came in the 60 s before."""
import base64
import collections
import json
import pathlib
import statistics
import sys

BEGIN = ("arrived", "left", "face_came", "sudden_sound", "conversation_over", "laughed", "quiet_hours")
LASTS_S, NONE_FOR_S = 18, 60


def files(paths):
    for path in map(pathlib.Path, paths):
        yield from sorted(path.rglob("*.jsonl")) if path.is_dir() else [path]


def read(paths):
    seen = set()
    for path in files(paths):
        with open(path, encoding="utf-8") as lines:
            for line in lines:
                if '"world/events"' not in line:
                    continue
                try:
                    row = json.loads(line)
                    if (row["header"].get("topic") or row.get("topic")) != "world/events":
                        continue
                    told = json.loads(base64.b64decode(row["payload_b64"]))
                except (ValueError, KeyError, TypeError, AttributeError):
                    continue
                for event in told if isinstance(told, list) else told.get("events", [told]):
                    if isinstance(event.get("kind"), str) and isinstance(event.get("at_us"), int):
                        seen.add((event["at_us"] / 1e6, event["kind"]))
    return sorted(seen)


events = read(sys.argv[1:])
if not events:
    sys.exit("no world/events in it")
print(f"{len(events)} events in {(events[-1][0] - events[0][0]) / 60:.0f} min: {dict(collections.Counter(k for _, k in events).most_common())}")
for kind in BEGIN:
    at = [t for t, k in events if k == kind]
    fresh = [t for n, t in enumerate(at) if n == 0 or t - at[n - 1] > NONE_FOR_S]
    if not fresh:
        continue
    gaps = [b - a for a, b in zip(at, at[1:])]
    print(f"\n{kind}: {len(at)}, of these {len(fresh)} with none of its kind in the {NONE_FOR_S} s before" + (f"; in the middle {statistics.median(gaps):.0f} s apart" if gaps else ""))
    runs = collections.Counter()
    for t in fresh:
        runs[" ".join(f"{k}+{int((u - t) // 3)}" for u, k in events if t <= u <= t + LASTS_S and k not in ("outcome", kind))[:200] or "nothing more"] += 1
    for run, times in runs.most_common(6):
        print(f"  {times} x  {run}")
print("\n(+N: in the Nth step of 3 s after it)")

# Who comes: do they turn to the lamp, and how long after their coming? The thinking's first step is about a second after it.
came = [t for t, k in events if k == "arrived"]
if came:
    turned, passed = [], []
    for n, t in enumerate(came):
        until = min([u for u, k in events if u > t and k == "left"] + came[n + 1 : n + 2] + [events[-1][0]])
        first = next((u for u, k in events if k == "facing" and t - 1 <= u <= until), None)
        turned.append(max(0, first - t)) if first is not None else passed.append(until - t)
    print(f"\nOf {len(came)} who came, {len(turned)} turned to the lamp" + (f": in the middle {statistics.median(turned):.1f} s after they came, "
          f"{sum(x <= 1 for x in turned)} within 1 s, {sum(1 < x <= 3 for x in turned)} within 3 s, {sum(3 < x <= 10 for x in turned)} within 10 s, {sum(x > 10 for x in turned)} later" if turned else ""))
    if passed:
        print(f"{len(passed)} never did, and were there for {statistics.median(passed):.0f} s in the middle, the last minute in which nobody is seen counted in")
