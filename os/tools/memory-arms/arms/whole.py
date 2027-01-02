#!/usr/bin/env python3
"""The ceiling: every line so far, handed to the answer model whole. It searches nothing and keeps nothing on the disk.

    whole.py FOLDER     WHOLE_MOST: so many characters at the most, or all without it. What doesn't fit are the oldest lines, each whole:
                        it is the ceiling only for a record that fits, and else "the newest, as far as they fit" """
import json, os, sys
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
MOST = int(os.environ.get("WHOLE_MOST", "0"))
lines, talks = {}, set()


def told(line):
    return f"[{datetime.fromtimestamp(line['at_ms'] / 1000, ZONE):%Y-%m-%d %H:%M}] {line['who']}: {line['text']}"


def fitting():
    """The lines that fit, newest first taken, in their order."""
    if not MOST:
        return list(lines.items())
    kept, room = [], MOST
    for name, line in sorted(lines.items(), key=lambda one: one[1]["at_ms"], reverse=True):
        room -= len(told(line)) + 1
        if room < 0:
            break
        kept.append((name, line))
    return kept[::-1]


for asked in map(json.loads, sys.stdin):
    op, answer = asked["op"], {"ok": True}
    if op == "load":
        lines |= {line["id"]: line for line in asked["lines"]}
        talks |= {line["talk"] for line in asked["lines"]}
    elif op == "ask":
        kept = fitting()
        answer = {"found": "\n".join(told(line) for _, line in kept), "ids": [name for name, _ in kept]}
    elif op == "forget":
        lines = {name: line for name, line in lines.items() if name not in asked["ids"]}
    elif op == "look":
        held = sum(asked["words"].lower() in line["text"].lower() for line in lines.values()) if asked["words"] else 0
        answer = {"places": held, "files": 0, "talks": len(talks), "empty": 0}
    elif op == "about":
        answer = {"name": "whole", "version": "every line", "settings": {"most": MOST, "lines": len(fitting()), "of": len(lines)}}
    elif op != "settle":
        answer = {"cannot": f"no op {op}"}
    print(json.dumps(answer), flush=True)
