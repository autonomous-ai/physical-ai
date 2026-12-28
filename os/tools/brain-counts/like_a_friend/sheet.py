#!/usr/bin/env python3
"""Does it answer like a good friend: small talk, a sad moment, a joke, a long talk? What was said and what the lamp answered, side by side, to be read by hand.

    python3 -B sheet.py FOLDER... > sheet.txt      played `friend24.json` or `long40.json`: cases.jsonl.gz and bus.jsonl.gz (or lamp/voice_line.jsonl) in each
    python3 -B sheet.py --count sheet.txt          what the marks add up to

The lines are made up, so sheet and answers may be shown; a line of somebody in the room never gets into it: only what was played, and what the lamp said between
that line and the next. Each row ends in a mark, written by a person or a reader who hasn't built any of it: `y`, or the letter of the first thing wrong:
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


def said(folder):
    path = f"{folder}/lamp/voice_line.jsonl"
    if os.path.exists(path):
        for text in open(path):
            one = json.loads(text)
            if "payload_b64" in one:
                yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"])).get("text", "")
        return
    for text in gzip.open(f"{folder}/bus.jsonl.gz", "rt"):
        one = json.loads(text)
        if one.get("t") == "voice/line":
            yield one["at"], one["b"].get("text", "")
        elif one.get("header", {}).get("topic") == "voice/line":
            yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"])).get("text", "")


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
    for folder in args:
        lines = sorted(said(folder))
        cases = [json.loads(text) for text in gzip.open(f"{folder}/cases.jsonl.gz", "rt")]
        for case, after in zip(cases, cases[1:] + [None]):
            begins = case["said"][0]["from"]
            ends = after["said"][0]["from"] if after else case["z"]
            words = " ".join(" ".join(text for at, text in lines if begins < at < ends).split())
            print(" | ".join([case["id"], case.get("kind") or "none told", case["said"][0]["words"], words.replace("|", "/") or "(nothing)", ""]))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
