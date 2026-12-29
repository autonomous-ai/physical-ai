"""Does the FIRST writer ask show the old fact's number? #13165, 8199108906.

python3 -B first_number.py --check
python3 -B first_number.py --records DAY ... --since 2026-12-29T00:00+07:00 --until 2026-12-30T05:30+07:00

Run only on the recording Mac. DAY is a day.*.jsonl file or folder. No
model, text, IDs, times or paths in the output. Exclude withheld rounds.
Count once per line decision, using only its first writer system message.
A later tool result cannot supply a number to the first ask.

Calls can locate candidates but cannot tell us the person's intent.
For an independent denominator, --targets takes a local JSON object
mapping hand-identified decision IDs to positive old fact numbers. Include
both acted-on and missed corrections. Never share or commit the key.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys

from removal_order import millis, rows

SECTION = "What memory holds that may bear on this line, oldest first."
KEPT = re.compile(r"^ *- kept \(number ([0-9]+)\)(?:,|:)", re.M)


def numbers(messages, parts):
    """Only in the initial recall section. Ignore wishes, dialogue and tool messages."""
    if not messages or messages[0].get("role") != "system":
        return None
    content = messages[0].get("content")
    pieces = content if isinstance(content, list) else [content]
    text = []
    for piece in pieces:
        if isinstance(piece, dict):
            piece = piece.get("text") or parts.get(piece.get("part"))
        if not isinstance(piece, str):
            return None
        text.append(piece)
    system = "".join(text)
    if not system.strip():
        return None
    section = system.partition(SECTION)[2].split("\n\n", 1)[0]
    return {int(n) for n in KEPT.findall(section)}


def measure(lines, since, until, targets=None):
    parts, first, candidates = {}, {}, {}
    skipped = Counter()
    for line in lines:
        if not line.strip():
            continue
        row = json.loads(line)
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
            continue
        if row.get("by") not in ("mind", "talker") or row.get("what") not in ("asked", "answered"):
            continue
        facts = row.get("facts") or row
        if facts.get("cause") != "line" or not since <= row["at_ms"] < until:
            continue
        ident = row["id"]
        words = {} if row.get("withheld") else row.get("words") or row
        if row["what"] == "asked":
            if facts["round"] != 1:
                continue
            shown = numbers(words.get("messages"), parts)
            if ident in first and first[ident] != shown:
                raise ValueError("conflicting first messages")
            first[ident] = shown
            continue
        if facts.get("ended") != "whole" or not isinstance(words.get("calls"), list):
            skipped["incomplete or unavailable replies"] += 1
            continue
        names, ids = candidates.setdefault(ident, (set(), set()))
        for call in words["calls"]:
            fn = call.get("function") or call
            name = fn["name"]
            if name == "correct":
                args = fn.get("args", fn.get("arguments"))
                if isinstance(args, str):
                    try:
                        args = json.loads(args)
                    except ValueError:
                        args = None
                if not isinstance(args, dict):
                    skipped["unreadable corrections"] += 1
                    continue
                if args.get("asked_number") is not None:
                    continue
                if type(args.get("number")) is int:
                    ids.add(args["number"])
            names.add(name)
    counts = Counter()
    for ident, shown in first.items():
        if shown is None:
            skipped["first ask unavailable"] += 1
            continue
        counts["first asks"] += 1
        counts["any numbered fact"] += bool(shown)
        names, ids = candidates.get(ident, (set(), set()))
        if "correct" in names or {"remember", "forget"} <= names:
            counts["candidate decisions"] += 1
            counts["candidate with any number"] += bool(shown)
            if ids:
                counts["numbered corrections"] += 1
                counts["all cited numbers visible"] += ids <= shown
    if targets is not None:
        for ident, target in targets.items():
            if type(target) is not int or target <= 0:
                raise ValueError("bad target")
            if first.get(ident) is None:
                skipped["target unavailable"] += 1
            else:
                counts["identified replacements"] += 1
                counts["actual target visible"] += target in first[ident]
    return counts, skipped


def check():
    def message(n):
        return [{"role": "system", "content": [{"part": "p"},
                SECTION + f"\n- on Friday:\n  - kept (number {n}), from you: sample\n\n- kept (number 77): other"]}]
    def event(i, what, r=1, **words):
        return dict(id=i, by="talker", what=what, at_ms=100, words=words,
                    facts=dict(cause="line", round=r, ended="whole"))
    fixture = [{"what": "part", "is": "p", "text": "prefix\n\n"}]
    for i in range(1, 5):
        fixture.append(event(str(i), "asked", messages=message(i)))
    fixture.extend([fixture[-1], event("1", "answered", calls=[dict(name="correct", args=dict(number=1))]),
                    event("2", "asked", 2, messages=message(77)),
                    event("2", "answered", 2, calls=[dict(name="correct", args=dict(number=77))]),
                    event("3", "answered", calls=[dict(name="remember"), dict(name="forget")]),
                    event("4", "answered", calls=[dict(name="correct", args=dict(asked_number=4))]),
                    event("5", "asked", messages=[]), dict(event("6", "asked", messages=message(6)), withheld="care")])
    c, skip = measure(map(json.dumps, fixture), 100, 101, {"1": 1, "2": 77, "5": 5, "6": 6})
    assert c == {"first asks": 4, "any numbered fact": 4, "candidate decisions": 3,
                 "candidate with any number": 3, "numbered corrections": 2,
                 "all cited numbers visible": 1, "identified replacements": 2, "actual target visible": 1}
    assert skip == {"first ask unavailable": 2, "target unavailable": 2}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--records", type=Path, nargs="+")
    parser.add_argument("--targets", type=Path)
    parser.add_argument("--since", type=millis)
    parser.add_argument("--until", type=millis)
    args = parser.parse_args()
    if args.check:
        check()
        print("First-ask, part, privacy and target controls passed.")
    else:
        if args.since is None or args.until is None or args.since >= args.until:
            parser.error("give --since and a later --until")
        try:
            targets = json.loads(args.targets.read_text()) if args.targets else None
            c, skipped = measure(rows(args.records), args.since, args.until, targets)
        except (KeyError, TypeError, AttributeError, OSError, ValueError, IndexError, EOFError) as err:
            sys.exit(f"Invalid input ({type(err).__name__}). No count.")
        print("Skipped", dict(skipped))
        if not c["first asks"]:
            sys.exit("No readable first asks. No count.")
        print("First asks with any numbered fact", c["any numbered fact"], "/", c["first asks"])
        print("Correction or remember+forget with any number", c["candidate with any number"], "/", c["candidate decisions"])
        print("Cited numbers visible on first ask", c["all cited numbers visible"], "/", c["numbered corrections"])
        if c["identified replacements"]:
            print("Actual target visible", c["actual target visible"], "/", c["identified replacements"])
        else:
            print("No independently identified targets. Matching old facts unmeasured.")
