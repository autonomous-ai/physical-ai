"""First audible reply to requested act, for the controlled asks-12 and asks-21 plays.

python3 -IB ask_timing.py RUN12 RUN21
Read cases.jsonl and bus.jsonl (also .gz). Print only case numbers, event
labels and elapsed times. No transcript, speaker identity, absolute clocks
or raw IDs. This is timing evidence, not a judgment of what the body did.

The recorder clock assigns the first observation of a hearing line to a
scripted interval. An act and a reply must link to that same line. Follow
both past case boundaries. Use only lamp microseconds for the subtraction.
A cut, step, unlinked act, hidden reply or missing start cannot show lateness.
"""
import argparse
import base64
from bisect import bisect_right
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ask_evidence import Speech, read

# Ordered by case ID, not play order. In asks-21 the return to neutral is last.
TARGETS = (None, "stand", "left", "warm", "nod", "up", "dim", "shake", "blue",
           "down", "off", "on", "front", "bright", "dim", "right", "left", "warm",
           "nod", "green", "red", "nod shake", "white up", "down", "nod", "yawn",
           "curious", "shake", "", "", "front plain", "", "", "")
NAMES = {
    "stand": {"stand", "normal", "stand-up", "pose", "run"},
    "left": {"aim_left", "look_left"}, "right": {"aim_right", "look_right"},
    "up": {"aim_up", "look_up"}, "down": {"look_down", "aim_down", "aim_desk"},
    "front": {"aim_user", "look_at_face"}, "nod": {"nod"}, "shake": {"headshake"},
    "yawn": {"yawn"}, "curious": {"curious"},
}
LIGHT = {"warm": {"warmer", "warm", "orange", "candlelight", "sunset", "yellow"},
         "dim": {"dimmer"}, "bright": {"brighter"}, "on": {"on"},
         "plain": {"on", "white", "warm"}, "off": {"off"}, "blue": {"blue"},
         "white": {"white"}, "green": {"green"}, "red": {"red"}}
TOPICS = {"hearing/line", "mind/decision", "voice/line", "voice/saying",
          "speaker/played", "act/request", "act/progress"}


def matches(target, event):
    verb, _, name = event.get("what", "").partition(".")
    if target in LIGHT:
        return verb == "light" and (name in LIGHT[target] or
                (target in ("bright", "dim") and name.isdigit()))
    return event.get("kind") in ("move", "skill") and (name or verb) in NAMES[target]


def interval(block, events):
    if any(b.get("began") is False for b in events):
        return "?never-began"
    starts = {b.get("at_us") for b in events if b["status"] == "started"
              and b.get("began", True)}
    if not starts:
        return "?no-start"
    if len(starts) != 1 or not all(isinstance(t, int) and t > 0 for t in starts):
        return "?start"
    if not block:
        return "?sound"
    begin, end = block[-2:]
    if not (isinstance(begin, int) and isinstance(end, int) and 0 < begin < end):
        return "?clock"
    at = starts.pop()
    low, high = at - end, at - begin
    mark = "within" if high <= 2000000 else "late" if low > 2000000 else "?"
    return f"{mark}[{low},{high}]"


def measure(cases, bus):
    starts = [c["said"][0]["from"] for c in cases]
    codes = [c["id"] for c in cases]
    if (not codes or starts != sorted(set(starts)) or len(set(codes)) != len(codes)
            or any(not re.fullmatch(r"asks-(0[1-9]|[12][0-9]|3[0-3])", c) for c in codes)
            or any(len(c["said"]) != 1 for c in cases)):
        raise ValueError
    def slot(at):
        i = bisect_right(starts, at) - 1
        return codes[i] if i >= 0 else None

    lines, decisions, requests = {}, {}, {}
    progress, voices, linked = defaultdict(list), defaultdict(set), defaultdict(list)
    hidden, split = set(), set()
    speech, counts = Speech(), Counter()
    for row in bus:
        topic = (row.get("header") or {}).get("topic") or row.get("t")
        if topic not in TOPICS:
            continue
        counts[topic] += 1
        if "header" in row:
            at = row["header"]["at_unix_ms"]
            b = json.loads(base64.b64decode(row["payload_b64"]))
        else:
            at, b = row["at"], row["b"]
        if isinstance(b, str):
            b = json.loads(b)
        if topic == "hearing/line" and b.get("line"):
            lines[b["line"]] = min(lines.get(b["line"], at), at)
            if b.get("withheld") or b.get("private_read"):
                hidden.add(b["line"])
        elif topic == "mind/decision" and b.get("cause") == "line":
            key = b["cause_id"]
            decisions[b["id"]] = key
            if b.get("also"):
                split.update([key, *b["also"]])
            if b.get("withheld"):
                hidden.add(key)
        elif topic == "act/request":
            requests[b["id"]] = (b.get("asked_by") or (b.get("action") or {}).get("answers"),
                                 b.get("cause"))
        elif topic == "act/progress" and b.get("kind") in ("move", "light", "skill"):
            progress[b["id"]].append(b)
        elif topic in ("voice/line", "voice/saying", "speaker/played"):
            speech.take(topic, at, b)

    for _, ask, key, cut in speech.lines:
        voices[key].add(ask)
        if cut:
            hidden.add(key)
    for ident, events in progress.items():
        owner, cause = requests.get(ident, (None, None))
        refs = {v for v in [owner, *(e.get("asked_by") for e in events)] if v}
        causes = {v for v in [cause, *(e.get("cause") for e in events)] if v}
        owners = {decisions.get(r, r) for r in refs | causes}
        keys = owners.intersection(lines)
        if len(keys) == 1 and len(owners) == 1:
            linked[keys.pop()].append((ident, events))
    groups = defaultdict(list)
    for key, first_seen in lines.items():
        if key in voices or key in linked or key in decisions.values():
            groups[slot(first_seen)].append(key)

    yield "us start-minus-sound " + " ".join(f"{t}={counts[t]}" for t in sorted(TOPICS))
    for case in codes:
        targets = TARGETS[int(case[-2:])].split()
        if not targets:
            yield case + " n/a"
            continue
        keys = groups[case]
        if len(keys) != 1 or keys[0] in split:
            yield case + (" ?multiple-lines" if keys else " ?no-link")
            continue
        key = keys[0]
        asks = voices[key]
        block, reason = None, "no-voice" if not asks else "multiple-voices"
        if key in hidden or asks.intersection(speech.hidden):
            yield case + " ?cut-or-private"
            continue
        if len(asks) == 1 and None not in asks:
            block, reason = speech.first(next(iter(asks)))
        parts = []
        for target in targets:
            found = []
            for ident, events in linked[key]:
                if not all(matches(target, e) for e in events):
                    continue
                tag = "marked:" if re.search(r"-[mf]\d+$", ident) else ""
                if target == "stand" and events[0].get("what") == "run":
                    tag += "check-pose:"
                found.append(tag + interval(block, events))
            parts.append(target + "=" + (" ".join(found) if found else "?no-match"))
        yield " ".join([case, reason, *parts])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("run", nargs="+", type=Path)
    try:
        for run in p.parse_args().run:
            cases = list(read(run, "cases"))
            expected = range(1, 13) if len(cases) == 12 else range(13, 34)
            if sorted(c["id"] for c in cases) != [f"asks-{i:02}" for i in expected]:
                raise ValueError
            for line in measure(cases, read(run, "bus")):
                print(line)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError):
        p.exit(1, "Expected an asks-12 or asks-21 run and its bus recording.\n")
