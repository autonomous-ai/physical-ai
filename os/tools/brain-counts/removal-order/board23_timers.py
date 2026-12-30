"""#13165 8204391512 §3. Count set_timer requests by route on bdf4432363.

python3 -IB board23_timers.py t1230m-b23-clock-typed
Also accepts the day's bus file. Same window as Hearing's first count.
No words, arguments, times or identifiers leave the reader. MindAct records
the request. For the lamp’s own timers, yours.rs also records acceptance. A direct request may span several tool rounds.
"""
import argparse
import base64
from collections import Counter, defaultdict
import datetime as dt
import gzip
import json
from pathlib import Path

ICT = dt.timezone(dt.timedelta(hours=7))
START = int(dt.datetime(2026, 12, 30, 6, 17, tzinfo=ICT).timestamp()) * 1000
END = START + 23 * 60_000
TOPICS = {"mind/decision", "hearing/line", "call/verdict", "schedule/next"}


def events(path):
    if path.is_dir():
        path = next((path / n for n in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl",
                                         "rec.jsonl.gz") if (path / n).is_file()), path)
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as stream:
        for line in stream:
            if not any(t in line for t in TOPICS):
                continue
            row = json.loads(line)
            if "header" in row:
                topic, at = row["header"]["topic"], row["header"]["at_unix_ms"]
            else:
                topic, at = row["t"], row["at"]
            if topic not in TOPICS or not START <= at < END:
                continue
            body = base64.b64decode(row["payload_b64"]) if "header" in row else row["b"]
            yield topic, body if isinstance(body, dict) else json.loads(body)


def origin(key, heard, typed):
    if not key:
        return "unmatched"
    if key in typed or key.startswith("typed-"):
        return "typed"
    if key.startswith("own-"):
        return "own callback"
    return "untyped" if key in heard else "unmatched"


def count(rows):
    seen, heard, typed = set(), set(), set()
    scheduled, own = set(), set()
    snapshots = defaultdict(list)
    for topic, body in rows:
        seen.add(topic)
        key = body.get("line")
        if topic in ("hearing/line", "call/verdict") and key:
            if topic == "call/verdict" and not body.get("settled"):
                continue
            heard.add(key)
            if body.get("opened") == "typed" or (body.get("called") or {}).get("why") == "typed":
                typed.add(key)
        elif topic == "mind/decision" and body.get("cause") == "line":
            if not body.get("id"):
                raise ValueError("missing decision id")
            snapshots[body["id"]].append(body)
        elif topic == "schedule/next":
            # A second, independent total only. ScheduleNext has no decision id.
            for item in body["items"]:
                born = item.get("first_set_unix_ms", item["set_unix_ms"])
                if item["kind"] == "timer" and START <= born < END:
                    scheduled.add(item["id"])
                    if item.get("yours"):
                        own.add(item["id"])
    if not {"mind/decision", "hearing/line"} <= seen:
        raise ValueError("missing decisions or lines in the morning window")

    totals, decisions, accepted = Counter(), Counter(), Counter()
    for versions in snapshots.values():
        keys = {v.get("cause_id") for v in versions}
        group = origin(next(iter(keys)), heard, typed) if len(keys) == 1 else "unmatched"
        if any(v.get("also") or v.get("withheld") for v in versions):
            group = "unmatched"
        # An early publication can lack the later acts. Subsequent versions
        # append to the vector, so two timers in one decision still count twice.
        acts = [[a for a in v.get("acts", []) if a["verb"] == "set_timer"] for v in versions]
        if not any(acts):
            continue
        decisions[group] += 1
        for n in range(max(map(len, acts))):
            flags = [a[n].get("looked_back", False) for a in acts if n < len(a)]
            # MindAct in this build omits false. Never infer a route from time.
            if all(f is True for f in flags):
                route = "look back"
            elif all(f is False for f in flags):
                route = "direct"
            else:
                route = "unknown"
            totals[group, route] += 1
            if all(a[n].get("setting") == "accepted" for a in acts if n < len(a)):
                accepted[group, route] += 1
    stock = (len(scheduled), len(own)) if "schedule/next" in seen else None
    return decisions, totals, accepted, stock


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", type=Path)
    try:
        decisions, totals, accepted, stock = count(events(parser.parse_args().bus))
    except (OSError, KeyError, TypeError, AttributeError, ValueError):
        parser.error("NOT COUNTED: unreadable record or missing inputs in the clock window")
    print("board23 clock | decisions with set_timer | direct | look back | unknown | calls | accepted direct / back / unknown")
    for group in ("untyped", "own callback", "typed", "unmatched"):
        routes = ("direct", "look back", "unknown")
        cols = [totals[group, r] for r in routes]
        marked = " / ".join(str(accepted[group, r]) for r in routes)
        print(group, decisions[group], *cols, sum(cols), marked, sep=" | ")
    print("All requests", sum(totals.values()), "· distinct new timers seen on schedule/next",
          stock[0] if stock else "unavailable", "· yours", stock[1] if stock else "unavailable")
    print("Reference: 14 stray among 31. No per-item link to success. Unmatched excluded from attribution.")


if __name__ == "__main__":
    main()
