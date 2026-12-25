#!/usr/bin/env python3
"""The ceiling: every line so far, handed to the answer model whole. It searches nothing and keeps nothing on the disk.

    whole.py FOLDER"""
import json, os, sys
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
lines, talks = {}, set()


def told(line):
    return f"[{datetime.fromtimestamp(line['at_ms'] / 1000, ZONE):%Y-%m-%d %H:%M}] {line['who']}: {line['text']}"


for asked in map(json.loads, sys.stdin):
    op, answer = asked["op"], {"ok": True}
    if op == "load":
        lines |= {line["id"]: line for line in asked["lines"]}
        talks |= {line["talk"] for line in asked["lines"]}
    elif op == "ask":
        answer = {"found": "\n".join(map(told, lines.values())), "ids": list(lines)}
    elif op == "forget":
        lines = {name: line for name, line in lines.items() if name not in asked["ids"]}
    elif op == "look":
        held = sum(asked["words"].lower() in line["text"].lower() for line in lines.values()) if asked["words"] else 0
        answer = {"places": held, "files": 0, "talks": len(talks), "empty": 0}
    elif op == "about":
        answer = {"name": "whole", "version": "every line", "settings": {}}
    elif op != "settle":
        answer = {"cannot": f"no op {op}"}
    print(json.dumps(answer), flush=True)
