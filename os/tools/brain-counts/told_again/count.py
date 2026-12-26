#!/usr/bin/env python3
"""Does the thinking tell a timer that its voice tells?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… [RUNS=2] python3 -B count.py OUT.jsonl

`moments.json` holds 40 moments `pai-thought` really asked its model, from 24 plays of `made-timers` on the virtual lamp
of build 7 (invented words, no person's): 20 `due`, the first one with a timer due and not told yet, and 20 `told`, the
first one after its voice has told it. `due` is asked as it is, and once more without the sentence that says that its
voice tells it (`DUE`), as the thinking was asked before 26 Dec, 14:25.

Each answer is printed. `about` is a first sieve: the answer has a timer's word in it. Whether it wishes to *say* that,
a person reads.
"""
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
DUE = "A timer or a reminder is due now. Your voice tells them by itself, as soon as it can.\n"


def ask(kept, moment):
    body = {**kept["options"], "model": os.environ["MODEL"], "stream": False, "messages": [kept["system"], *moment]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "told-again-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        message = json.load(reply)["choices"][0]["message"]
    return (message.get("content") or "") + "".join(json.dumps(call["function"]) for call in message.get("tool_calls") or [])


def without(moment):
    """The moment without the sentence."""
    told = json.loads(json.dumps(moment))
    last = told[-1]
    parts = [last] if isinstance(last["content"], str) else [part for part in last["content"] if part.get("type") == "text"]
    key = "content" if parts[0] is last else "text"
    had = sum(part[key].count(DUE) for part in parts)
    for part in parts:
        part[key] = part[key].replace(DUE, "")
    assert had == 1, had
    return told


def main():
    kept = json.loads((HERE / "moments.json").read_text())
    things = sorted(set(re.findall(r"for the (\w+)\.", json.dumps([kept["due"], kept["told"]]))))
    word = re.compile(r"\b(timer|" + "|".join(map(re.escape, things)) + r")\b", re.I)
    arms = [("due", moment) for moment in kept["due"]] + [("due, without the sentence", without(moment)) for moment in kept["due"]]
    arms += [("told", moment) for moment in kept["told"]]
    rows = []
    with open(sys.argv[1], "w") as out:
        for run in range(int(os.environ.get("RUNS", "2"))):
            for number, (arm, moment) in enumerate(arms):
                row, began = {"run": run, "moment": number % 20 + 1, "arm": arm}, time.monotonic()
                try:
                    row["answer"] = ask(kept, moment)
                    row["about"] = bool(word.search(row["answer"]))
                except (OSError, ValueError, KeyError) as error:
                    row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                row["seconds"] = round(time.monotonic() - began, 1)
                rows.append(row)
                print(json.dumps(row, ensure_ascii=False), file=out, flush=True)
                print(f"{arm} {row['moment']}: {'ABOUT ' if row.get('about') else ''}{row.get('answer', row.get('failed'))[:400]}")
    print("\n| moment | asked | speaks of a timer | failed |\n|---|---:|---:|---:|")
    for arm in dict.fromkeys(row["arm"] for row in rows):
        mine = [row for row in rows if row["arm"] == arm]
        print(f"| {arm} | {len(mine)} | {sum(bool(row.get('about')) for row in mine)} | {sum('failed' in row for row in mine)} |")


if __name__ == "__main__":
    main()
