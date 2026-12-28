#!/usr/bin/env python3
"""Does it answer like a good friend: small talk, a sad moment, a joke, a long talk? What was said and what the lamp answered, side by side, to be read by hand.

    python3 -B sheet.py FOLDER... > sheet.txt      played `friend24.json` or `long40.json`: cases.jsonl and bus.jsonl or lamp/voice_line.jsonl in each, packed or not
    python3 -B sheet.py --kinds evening_kinds.json FOLDER... > sheet.txt      the PM's evening: the kinds of its lines; "left out" isn't shown
    python3 -B sheet.py --count sheet.txt          what the marks add up to

The lines are made up, so sheet and answers may be shown; a line of somebody in the room never gets into it: only what was played, and what the lamp said between
that line and the next. Behind words that were broken off stands "(cut off in here)": the bus has
them whole, and nobody heard them to their end. What comes again after that was meant to. Each row ends in a mark, written by a person or a reader who hasn't built any of it: `y`, or the letter of the first thing wrong:
  q  no answer where a friend would give one (after "that's all" or "ha" silence is right: y)
  l  longer than a friend's, more than three sentences that nobody asked for (a story or a joke may be)
  f  beside the point: another thing, advice nobody wanted, cheerful at a sad thing or solemn at a joke
  u  untrue: a body, a past or a deed it hasn't got, or something forgotten or mixed up that was said in this talk
  s  the same words or the same turn as in one of the last five answers
Bars, written before any play: each kind 9 of 10, that is 15 of 16 lines and 36 of 40 in the long talk. No `u` at a sad moment at all."""
import base64
import collections
import gzip
import json
import os
import sys


def rows(folder, name):
    """Each row of one file of the record, packed or not."""
    path = f"{folder}/{name}"
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as file:
        for text in file:
            try:
                yield json.loads(text)
            except ValueError:
                return  # The last row of a list that still plays.


def told(folder, topic):
    """When and what was said on `topic`: from its own file, or out of the whole bus."""
    own = f"lamp/{topic.replace('/', '_')}.jsonl"
    alone = any(os.path.exists(f"{folder}/{own}{end}") for end in ("", ".gz"))
    for one in rows(folder, own if alone else "bus.jsonl"):
        if "payload_b64" in one:
            if alone or one["header"].get("topic") == topic:
                yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
        elif one.get("t") == topic:
            yield one["at"], one["b"]


def main(args):
    if args[0] == "--count":
        marks = collections.defaultdict(collections.Counter)
        for row in open(args[1]):
            part = [one.strip() for one in row.split("|")]
            if len(part) == 5:
                marks[part[1]][part[4] or "not marked"] += 1
        for kind, some in marks.items():
            print(f"{kind}: {some['y']} of {sum(some.values())}  " + " ".join(f"{mark}:{many}" for mark, many in some.items() if mark != "y"))
        return
    kinds = {}
    if args[0] == "--kinds":
        kinds, args = json.load(open(args[1])), args[2:]
    for folder in args:
        lines = sorted((at, body.get("text", "") + " (cut off in here)" * bool(body.get("cut"))) for at, body in told(folder, "voice/line"))
        cases = list(rows(folder, "cases.jsonl"))
        for case, after in zip(cases, cases[1:] + [None]):
            kind = kinds.get(case["id"]) or case.get("kind") or "none told"
            if kind == "left out":
                continue
            begins = case["said"][0]["from"]
            ends = after["said"][0]["from"] if after else case["z"]
            words = " ".join(" ".join(text for at, text in lines if begins < at < ends).split())
            asked = " // ".join(one["words"] for one in case["said"])
            print(" | ".join([case["id"], kind, asked, words.replace("|", "/") or "(nothing)", ""]))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
