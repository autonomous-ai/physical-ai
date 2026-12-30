"""Trace five unmatched asks on b7896042ca. python3 -IB ask_links.py RUN12 RUN21

Only public event metadata. No private act/ask service traffic. A tool call
can have progress and no act/request publication. Keep original identifiers
internal and distinguish matching cause, matching asked_by and shared ID.
"""
import base64
from bisect import bisect_right
from collections import defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ask_evidence import read
from ask_timing import TARGETS, NAMES, LIGHT

CASES = {12, 15, 16, 17, 25}
TOPICS = {"hearing/line", "mind/decision", "act/request", "act/progress"}
KNOWN = {"tilt", "scanning", "confused"}.union(*NAMES.values(), *LIGHT.values())


def label(value):
    return value if value in KNOWN else "other"


def trace(cases, bus):
    times = [c["said"][0]["from"] for c in cases]
    if times != sorted(set(times)):
        raise ValueError
    seen, hidden = {}, set()
    decisions, events = defaultdict(list), defaultdict(list)
    for row in bus:
        header = row.get("header") or {}
        topic = header.get("topic") or row.get("t")
        if topic not in TOPICS:
            continue
        if header:
            at, b = header["at_unix_ms"], json.loads(base64.b64decode(row["payload_b64"]))
        else:
            at, b = row["at"], row["b"]
        if isinstance(b, str):
            b = json.loads(b)
        if topic == "hearing/line":
            if b.get("line"):
                key = b["line"]
                seen[key] = min(at, seen.get(key, at))
                if b.get("withheld") or b.get("private_read"):
                    hidden.add(key)
        elif topic == "mind/decision":
            if b.get("cause") == "line":
                decisions[b["id"]].append(b)
                if b.get("withheld") or b.get("also"):
                    hidden.add(b["cause_id"])
        elif topic == "act/request":
            action = b.get("action") or {}
            if action.get("kind") in {"act", "body", "light", "skill", "move"}:
                events[b["id"]].append(("request", b, action.get("what")))
        elif b["kind"] in {"move", "light", "skill"}:
            events[b["id"]].append(("progress", b, b["what"].split(".")[-1]))

    for index, case in enumerate(cases):
        if case["id"] not in {f"asks-{n:02}" for n in CASES}:
            continue
        n = int(case["id"][-2:])
        chosen = [(d, rows) for d, rows in decisions.items()
                  if bisect_right(times, seen.get(rows[-1]["cause_id"], -1)) == index + 1]
        yield f"asks-{n:02} target={TARGETS[n]} decisions={len(chosen)}"
        for d, rows in chosen:
            line = rows[-1]["cause_id"]
            if line in hidden or any(r["cause_id"] != line for r in rows):
                yield "  ?private-or-ambiguous"
                continue
            acts = [label(a.get("setting")) for a in rows[-1].get("acts", [])
                    if a["actor"] in {"body", "light", "skills"}]
            yield "  last=" + (",".join(acts) or "-")
            for ident, group in events.items():
                # b7896042ca mind/src/lib.rs:3628,6489. Never infer a
                # cause just from a suffix or from proximity in time.
                child = re.fullmatch(re.escape(d) + r"-([amf])\d+(?:-again)?", ident)
                refs = {b.get(k) for _, b, _ in group for k in ("cause", "asked_by")}
                if not child and not refs.intersection({d, line}):
                    continue
                if any(b.get("withheld") or b.get("private_read") for _, b, _ in group):
                    yield "  ?private"
                    continue
                route = {"a": "call", "m": "mark", "f": "feeling"}.get(
                    child[1] if child else None, "other")
                def links(part, field):
                    values = {b.get(field) for t, b, _ in group if t == part}
                    return "+".join(sorted({{line: "L", d: "D", None: "-"}.get(v, "X")
                                            for v in values}))
                fields = []
                for part in ("request", "progress"):
                    names = {label(v) for t, _, v in group if t == part}
                    if names:
                        fields.append(f"{part}={','.join(sorted(names))}"
                                      f"({links(part, 'cause')}/{links(part, 'asked_by')})")
                yield "  " + route + " " + " ".join(fields)


if __name__ == "__main__":
    try:
        if len(sys.argv) != 3:
            raise ValueError
        for folder, numbers in zip(sys.argv[1:], (range(1, 13), range(13, 34))):
            cases = list(read(Path(folder), "cases"))
            if sorted(c["id"] for c in cases) != [f"asks-{n:02}" for n in numbers]:
                raise ValueError
            for line in trace(cases, read(Path(folder), "bus")):
                print(line)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError):
        sys.exit("Expected asks-12 and asks-21 folders with cases and a saved bus.")
