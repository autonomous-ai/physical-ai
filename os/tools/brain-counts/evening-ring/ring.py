"""Trace 07 and 08 of pm-evening from the saved run. No network or model.

Show the last reading before 07, then changes through the start of 09.
state = what the ring took, drawn = what it showed, self = the world's
second-hand reading (only 'shown' confirms the ring). A reached event can
be for a temporary sign over the requested light. Never infer a shade from
a level, a request or a spoken answer. Missing observations stay unknown.
"""
import gzip
import json
import re
import sys
from pathlib import Path

COLOURS = "yellow red green blue cyan purple orange pink white warm".split()
TARGETS = COLOURS + "on off brighter dimmer warmer cooler 1 2 3 4 5".split()
TOPICS = ("light/command", "light/state", "light/drawn", "light/show",
          "light/reached", "world/state", "act/request", "act/progress", "voice/line")


def rows(run, name):
    path = run / (name + ".jsonl")
    stream = path.open() if path.exists() else gzip.open(str(path) + ".gz", "rt")
    with stream:
        for raw in stream:
            if raw.strip():
                yield json.loads(raw)


def light(b):
    if not b:
        return "unknown"
    if b.get("on") is False:
        return "off"
    if b.get("on") is True and b.get("colour") in COLOURS and b.get("level") in range(1, 6):
        return f"{b['colour']}/{int(b['level'])}"
    return "unknown"


def reading(topic, b):
    if topic == "light/show":
        return "person", light(b.get("person"))
    if topic == "world/state":
        lamp = (b.get("self") or {}).get("light") or {}
        seen = {True: "shown", False: "covered"}.get(lamp.get("drawn"), "unknown")
        return "self", light(lamp) + " " + seen
    if topic == "light/reached":
        return "reached", light(b.get("light"))
    return topic.split("/")[-1], light(b)


def shade(state):
    match = re.fullmatch(r"([a-z]+) at level ([1-5]) of 5", str(state))
    if match and match[1] in COLOURS:
        return match[1] + "/" + match[2]
    return "off" if state == "off" else "unknown"


def trace(run):
    starts = {}
    for c in rows(run, "cases"):
        match = re.match(r"^0?([789])(?:\D|$)", str(c["id"]))
        if match:
            n = int(match[1])
            if n in starts:
                raise SystemExit("duplicate case number")
            starts[n] = (c.get("said") or [{}])[0].get("from", c.get("a"))
    if not all(isinstance(starts.get(n), (float, int)) for n in (7, 8, 9)) or not starts[7] < starts[8] < starts[9]:
        raise SystemExit("need consecutive cases 07, 08 and 09 with increasing starts")

    events = []
    before = {}
    for record in rows(run, "bus"):
        topic, at = record.get("t"), record.get("at")
        if topic not in TOPICS or at is None or at >= starts[9]:
            continue
        b = record.get("b") or {}
        if topic.startswith("light/") or topic == "world/state":
            key, value = reading(topic, b)
            if at < starts[7]:
                if key in ("state", "drawn", "person", "self") and at >= before.get(key, (-1,))[0]:
                    before[key] = (at, value)
                continue
        elif at < starts[7]:
            continue
        elif topic == "act/request":
            action = b.get("action") or {}
            if action.get("what") != "light":
                continue
            target = str((action.get("args") or {}).get("to"))
            key = "talk" if b.get("from") == "talk" else "other"
            value = target if target in TARGETS else "other"
        elif topic == "act/progress":
            if b.get("kind") != "light" and b.get("what") != "light":
                continue
            key = "progress"
            value = " ".join(b[k] for k in ("status", "effect") if b.get(k) in
                             ("waits", "started", "done", "failed", "stopped", "already", "changed", "partly", "nothing"))
            for change in b.get("changes") or []:
                if change.get("thing") in ("your light", "light"):
                    value += f" {shade(change.get('was'))} -> {shade(change.get('now'))}"
        else:
            key, value = "voice", "cut" if b.get("cut") else "line"
        events.append((at, key, value))

    for key in ("state", "drawn", "person", "self"):
        if key in before:
            at, value = before[key]
            print(f"before 07 {at - starts[7]:+} ms {key} {value}")
        else:
            print(f"before 07 {key} unknown")
    events.sort(key=lambda event: event[0])
    for n in (7, 8):
        last = {}
        print(f"{n:02d} span {starts[n+1] - starts[n]} ms")
        for at, key, value in events:
            if starts[n] <= at < starts[n+1]:
                if key in ("state", "drawn", "person", "self", "reached") and last.get(key) == value:
                    continue
                print(f"{n:02d} +{at-starts[n]} ms {key} {value}")
                last[key] = value
        for key in ("state", "drawn", "self"):
            if key not in last:
                print(f"{n:02d} {key} no sample")


if __name__ == "__main__":
    trace(Path(sys.argv[1]))
