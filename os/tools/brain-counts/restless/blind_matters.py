#!/usr/bin/env python3
"""Blind sample for #13080, 28 Dec, over Mirror's first table (915bd2706b).

python3 -IB blind_matters.py RECORD
python3 -IB blind_matters.py --holder RECORD   # private terminal only
python3 -IB blind_matters.py --key RECORD      # only after grading

No model. Default output has no wishes, words, reasons, times of day or ids.
On the record holder only, read --holder locally and give the reader a short
anonymous paraphrase per number. Leave out names, quotes, private details,
decisions and what happened next. Mark sensitive or unclear cases unknown.
Keep the same files in the same order. No case is replaced.
"""
import argparse
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a_word_in as mirror

TOPICS = ("act/request", "act/progress", "world/state", "mind/decision", "voice/line")
REASONS = {"others_are_talking", "on_a_call", "held", "their_turn",
           "withdrawn", "user_interrupted", "superseded"}


def read(files):
    mirror.restless.TOPICS = TOPICS
    rows, facts = [], {}

    def state(text):
        room = mirror.room(text)
        if room != "room":
            return room, ""
        b = json.loads(text)["b"]
        people = b.get("people") or []
        near = sum(bool(p.get("near")) for p in people)
        facing = sum(bool(p.get("facing")) for p in people)
        count = b.get("people_in_view", len(people))
        return room, f"in view {int(count)}, near {near}, facing {facing}"

    mirror.restless.where = state
    for path in files:
        paths = ([p for p in sorted(path.iterdir()) if ".jsonl" in p.name
                  and not p.name.startswith("day.")] if path.is_dir() else [path])
        for part in paths:
            for at, topic, body in mirror.restless.rows(part):
                if topic == "world/state":
                    body, context = body
                    if context:
                        facts.setdefault(at, context)
                rows.append((at, topic, body))
    rows.sort(key=lambda row: row[0])
    return rows, facts


def sample(rows):
    eligible = [m for m in mirror.matters(rows)
                if m["room"] and not m["heard"] and not m["turned"]
                and not m["before"] and m["why"] not in mirror.TOLD]
    # Freeze the published pool. Do not silently switch days or definitions.
    if len(eligible) != 123:
        raise ValueError("expected the 123 misses on 28 Dec")
    return random.Random(13080).sample(eligible, 20)


def render(rows, facts, mode):
    chosen = sample(rows)
    asks = {}
    for at, topic, body in rows:
        if topic == "act/request":
            asks.setdefault(body["id"], (at, body))
    for n, m in enumerate(chosen, 1):
        if mode == "key":
            print(n, m["why"] if m["why"] in REASONS else "other")
            continue
        # Only what had been chosen by the time the first opening came.
        at, body = max((asks[key] for key in sorted(m["asks"])
                        if asks[key][0] <= m["room"]), key=lambda item: item[0])
        age = (m["room"] - at) / 1000
        line = f"{n:02d}  {age:.1f} s  {facts[m['room']]}"
        if mode == "holder":
            text = None if body.get("withheld") is not None else body["action"].get("what")
            # JSON escaping keeps control codes out of the terminal.
            line += "  " + json.dumps(text or "[unknown]", ensure_ascii=True)
        print(line)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--holder", action="store_true")
    mode.add_argument("--key", action="store_true")
    parser.add_argument("files", type=Path, nargs="+")
    args = parser.parse_args()
    if args.holder and not sys.stdout.isatty():
        parser.error("--holder needs a private terminal. Never send it to count prints.")
    try:
        render(*read(args.files), "holder" if args.holder else "key" if args.key else "blind")
    except (OSError, ValueError, TypeError, AttributeError, KeyError):
        sys.exit("Cannot reproduce the 123. Check the 28 Dec recording and topics.")


if __name__ == "__main__":
    main()
