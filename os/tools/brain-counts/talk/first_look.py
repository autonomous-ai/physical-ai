"""First pause and final snapshots of accepted others40 lines, no model or words out.

python3 -B first_look.py RUN...   (cases.jsonl + bus.jsonl, either may be gzipped)
A/B/... = speaker within this snapshot, ? unknown, + lamp, / current.
The earlier verdict marks are available to the program, absent from the
question. '-' settled closed, 'L' open, '?' unknown. Numbers in parentheses
are ages of speech in seconds. Use the journal to separate first from retry.
"""

import json
import re
import sys
from pathlib import Path

from judges58 import rows
from second_look import signature


def data(folder, name):
    path = folder / name
    for raw in rows(path if path.exists() else folder / (name + ".gz")):
        if name == "bus.jsonl" and not any(
            t in raw[:160]
            for t in ('"hearing/line"', '"world/state"', '"call/verdict"')
        ):
            continue
        try:
            obj = json.loads(raw)
        except ValueError:
            continue
        if isinstance(obj, dict):
            yield obj


def letters(who):
    if who == "lamp":
        return "+"
    return chr(65 + who) if isinstance(who, int) and who < 26 else "?"


def mark(called):
    return "?" if not called or "open" not in called else "L" if called["open"] else "-"


def describe(world, line, verdicts):
    if not world or not world.get("happened"):
        return "no-world"
    entries = world["happened"].get("entries", [])
    ids = {e["n"]: e.get("ref") for e in entries}
    full = signature(world, line, world["at_ms"] * 1000 + 999)
    before = []
    for n, _, who, age in full["before"]:
        called = mark(verdicts.get(ids[n])) if who != "lamp" else ""
        before.append(f"{letters(who)}{called}({age})")
    view = full["view"]
    camera = view if isinstance(view, int) or view == "shut" else "?"
    noise = (
        " noise"
        if (line.get("person_sure") is not None and line["person_sure"] < 50)
        else ""
    )
    return f"{' '.join(before[-6:])} /{letters(full['who'])} view={camera} {full['turned'] or '?'}{noise}"


def trace(events, cases):
    world = when = None
    pauses, finals, verdicts, opens, group = {}, {}, {}, {}, {}
    for row in events:
        topic, b, at = row.get("t"), row.get("b"), row.get("at")
        if not isinstance(b, dict):
            continue
        if topic == "world/state" and b.get("at_ms") and at is not None:
            world, when = b, at
            continue
        key = b.get("line")
        if not key:
            continue
        if topic == "call/verdict" and b.get("settled"):
            called = b.get("called") or {}
            verdicts[key] = called
            if called.get("open"):
                opens[key] = called.get("why")
        if (
            topic != "hearing/line"
            or not b.get("words")
            or b.get("since_name")
            or key in finals
        ):
            continue
        out = finals if b.get("final") else pauses
        if key in out or (out is pauses and not b.get("until_us")):
            continue
        out[key] = describe(world, b, verdicts)
        if out is finals:
            group[key] = "?"
            if world and b.get("start_us") is not None:
                began = when + b["start_us"] / 1000 - world["at_ms"]
                matches = [
                    (i, words)
                    for i, start, end, words in cases
                    if start - 500 <= began <= end + 500
                ]
                if len(matches) == 1:
                    i, words = matches[0]

                    def plain(x):
                        return re.sub(r"[^a-z0-9]", "", x.lower())

                    group[key] = str(i) + (
                        "" if plain(words) == plain(b["words"]) else "*"
                    )
    for k, why in opens.items():
        yield (
            group.get(k, "?"),
            why if why in ("for_me", "name", "touch") else "other",
            pauses.get(k, "."),
            finals.get(k, "."),
        )


if __name__ == "__main__":
    for k, path in enumerate(map(Path, sys.argv[1:]), 1):
        cases = [
            (i, s["from"], s["to"], s.get("words") or "")
            for i, c in enumerate(data(path, "cases.jsonl"), 1)
            for s in c.get("said") or []
            if isinstance(s, dict) and s.get("from") and s.get("to")
        ]
        for record in trace(data(path, "bus.jsonl"), cases):
            print(k, *record, sep=" | ")
