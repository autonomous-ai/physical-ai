"""answer24.py RUN ...     Runner's cases.jsonl and bus.jsonl (plain or gz).

Use the same 24 isolated calls as awake_misses.py. For a new standalone
24-case list with different IDs use anonymous ordinals. Follow the unique
text line by ID through the full recording. Keep the case decision count,
voice evidence, shared replies and late observations separate. "Later"
means after the last recorded event in that case, not a timeout. A missing
record cannot prove silence. No words, speakers or raw line IDs are printed.
"""
import argparse
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

from awake_misses import playback, reading
from soft_call import packed, read_stream, unpack

STILL = re.compile(r"st-(?:sam|dan|kar)-[1-8]")
TOPICS = ("call/verdict", "mind/decision", "voice/line")


def link(topic, body):
    if topic == "call/verdict" and body.get("settled"):
        opened = (body.get("called") or {}).get("open")
        yield body.get("line"), {True: "Y", False: "N"}.get(opened, "?")
    elif topic == "mind/decision":
        if body.get("cause", "line") == "line":
            if body.get("said"):
                state = body.get("over")
                yield body.get("cause_id"), state if state in ("whole", "cut") else "said"
            else:
                quiet = "no_words" if body.get("quiet") == "no_words" else "quiet"
                yield body.get("cause_id"), "acted" if body.get("acts") else quiet
        for earlier in body.get("also") or []:
            yield earlier, "shared"
    elif topic == "voice/line" and body.get("by") == "lamp":
        yield body.get("answers"), "interrupted" if body.get("cut") else "played"


def full_bus(path):
    index = defaultdict(list)
    counts = Counter()
    with read_stream(packed(path / "bus.jsonl")) as stream:
        for text in stream:
            if not any(t in text for t in TOPICS):
                continue
            record = json.loads(text)
            if "t" not in record and "header" not in record:
                continue
            event = unpack(record)
            if not event:
                continue
            at, topic, body = event
            if topic not in TOPICS or not isinstance(body, dict):
                continue
            counts[topic] += 1
            for line, item in link(topic, body):
                if line:
                    index[line].append((at, item))
    if not counts:
        raise ValueError("No verdict, decision or voice coverage in the list bus")
    return index, counts


def cases(path):
    with read_stream(packed(path / "cases.jsonl")) as stream:
        all_cases = [json.loads(text) for text in stream]
    known = [c for c in all_cases if STILL.fullmatch(c.get("id", ""))]
    selected = known or all_cases
    if len(selected) != 24 or len({c["id"] for c in selected}) != 24:
        raise ValueError("Need 24 distinct calls at rest")
    for i, c in enumerate(selected, 1):
        if len(c["said"]) != 1:
            raise ValueError("Need one playback per case")
        yield c["id"] if known else f"case-{i:02}", c


def evidence(case, bus, used):
    start, rows, lines, _, _ = playback(case)
    until = max((e["at"] for e in case["events"]), default=start)
    text = [key for key, seq in lines.items() if any(b.get("words") for b in seq)]
    if len(text) != 1:
        return "split" if text else "no-text", {}
    key, = text
    if key in used:
        raise ValueError("Same line in two playbacks")
    used.add(key)
    case_items = [(at, item) for at, t, b in rows for line, item in link(t, b) if line == key]
    full = sorted(((at, item) for at, item in bus.get(key, []) if at > start - 300), key=lambda row: row[0])
    facts = dict(case_items=case_items, full=full, until=until)
    first = next(b for b in lines[key] if b.get("words"))
    final = next((b for b in reversed(lines[key]) if b.get("final")), None)
    name = reading(final, False) if final and final.get("again") != "coming" else "?"
    return reading(first, False) + ">" + name, facts


def show(path):
    bus, counts = full_bus(path)
    print("bus records", dict(counts))
    print("play name(first>last) | case | bus | after last case event")
    sums, used = Counter(), set()
    for key, c in cases(path):
        name, result = evidence(c, bus, used)
        sums["played"] += 1
        if not result:
            print(key, name, "| unattributed")
            sums[name] += 1
            continue
        case = [v for _, v in result["case_items"]]
        full = [v for _, v in result["full"]]
        later = [v for at, v in result["full"] if at > result["until"]]
        print(key, name, *("| " + (" ".join(items) or "-") for items in (case, full, later)))
        speech = {"said", "whole", "cut"}
        sums["case_said"] += bool(speech.intersection(case))
        sums["bus_said"] += bool(speech.intersection(full))
        sums["voice_line"] += bool({"played", "interrupted"}.intersection(full))
        sums["shared"] += "shared" in full
        replies = speech | {"played", "interrupted"}
        sums["direct_either"] += bool(replies.intersection(case + full))
        sums["whole"] += bool({"whole", "played"}.intersection(case + full))
        sums["cut"] += bool({"cut", "interrupted"}.intersection(case + full))
        earlier = [v for at, v in result["full"] if at <= result["until"]]
        sums["only_later"] += bool(replies.intersection(later) and not replies.intersection(case + earlier))
    print(dict(sums))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    for run in parser.parse_args().runs:
        show(run)
