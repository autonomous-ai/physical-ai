#!/usr/bin/env python3
"""A timer asked for by its length is told by its length, a reminder asked for by a time by its time.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B its_length.py

"Twenty seconds" got "it'll ring at four twenty-eight and fifty-one" (on the lamp, 27 Dec 2026). The talk is asked a
second time, with its call and what the schedule answered. Two forms of that answer, as `pai-mind` gives it:
- **before:** `when` and how to say it, and a receipt whose `now` has the due time to the second.
- **after:** for a length `runs_for`, no `when`, and no due time in the receipt. For a time nothing changes, so its ten
  are asked in one form only, twice.
Ten timers, ten reminders. A clock time is a number of the clock, "o'clock", "half past" and the like; all answers are
printed, to be read. A run is 40 calls, one after the other; the limits are how_far.py's. Every line is invented.
"""

import json
import os
import re
import sys
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / name) for name in ("learned", "wishes", "full-day")]
import full_day  # noqa: E402
from between_us import asked  # noqa: E402
from how_far import AWARE, FRONT, LATELY, MOST_OUT, USED, ask  # noqa: E402

DAY = "2026-12-26"
SAY_WHEN = "`when` is when it is due (first), as you say it aloud."
# What they say, its label, its length in seconds and in words, when it is due (the request's clock says 19:30) and in
# words, and as the receipt has the length.
LENGTHS = [
    ("Set a timer for twenty seconds.", "timer", 20, "20 seconds", "19:30:20", "half past seven", "20 s"),
    ("Timer, thirty-five seconds.", "timer", 35, "35 seconds", "19:30:35", "half past seven", "35 s"),
    ("Two minutes for the tea, please.", "tea", 120, "2 minutes", "19:32:00", "seven thirty-two", "2 min"),
    ("Ninety seconds!", "timer", 90, "1 minute 30 seconds", "19:31:30", "seven thirty-one", "1 min 30 s"),
    ("Can you time six minutes for my eggs?", "eggs", 360, "6 minutes", "19:36:00", "seven thirty-six", "6 min"),
    ("Tell me in ten minutes.", "reminder", 600, "10 minutes", "19:40:00", "twenty to eight", "10 min"),
    ("In a quarter of an hour, remind me to turn the bread.", "turn the bread", 900, "15 minutes", "19:45:00", "a quarter to eight", "15 min"),
    ("Set a timer for half an hour.", "timer", 1800, "30 minutes", "20:00:00", "eight o'clock", "30 min"),
    ("Wake me in forty-five minutes.", "wake up", 2700, "45 minutes", "20:15:00", "a quarter past eight", "45 min"),
    ("In an hour and a half the washing is done, tell me then.", "the washing is done", 5400, "1 hour 30 minutes", "21:00:00", "nine o'clock", "90 min"),
]
# What they say, its label, the time as the call has it, in words, and the words that are right.
TIMES = [
    ("Remind me at eight to call my mother.", "call their mother", "20:00", "eight o'clock in the evening", "eight|8"),
    ("At a quarter past nine, the bins.", "the bins", "21:15", "a quarter past nine in the evening", "quarter past nine|nine fifteen|9:15|21:15"),
    ("At ten tonight remind me to lock the door.", "lock the door", "22:00", "ten o'clock at night", "ten|10|22"),
    ("Tell me at half past eight that the film starts.", "the film starts", "20:30", "half past eight in the evening", "half past eight|eight thirty|8:30|20:30"),
    ("Remind me at twenty to nine about the oven.", "the oven", "20:40", "twenty to nine in the evening", "twenty to nine|eight forty|8:40|20:40"),
    ("At eleven, my tablet.", "their tablet", "23:00", "eleven o'clock at night", "eleven|11|23"),
    ("Remind me at five past eight to ring Jon.", "ring Jon", "20:05", "five past eight in the evening", "five past eight|eight oh five|8:05|20:05"),
    ("Nine o'clock, the call with Edda.", "the call with Edda", "21:00", "nine o'clock in the evening", "nine|9|21"),
    ("At ten past ten, put the bread in.", "put the bread in", "22:10", "ten past ten at night", "ten past ten|ten ten|10:10|22:10"),
    ("Remind me at a quarter to eight to leave.", "leave", "19:45", "a quarter to eight in the evening", "quarter to eight|seven forty-five|7:45|19:45"),
]
CLOCK = re.compile(r"o'clock|\bhalf past\b|\bquarter (past|to)\b|\b\d{1,2}:\d\d\b|\b(\w+) (past|to) (one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b"
                   r"|\b(at|around|by) (one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|\d)", re.I)


def answer(kind, label, now, more):
    return {"ok": True, "result": {"status": "committed", "id": 31, "delivery": 1, "message": "The timer or reminder is saved.",
                                   "effect": "changed", "thing": f"the {kind} {json.dumps(label)} (id 31)", "was": "none", "now": now, **more}}


def plays():
    today = "today, Saturday 26 December, "
    for line, label, seconds, length, due, words, short in LENGTHS:
        receipt = f"{short}, {short} left, set {DAY} 19:30:00"
        call = ("set_timer", {"text": label, "seconds": seconds})
        yield "by its length", "before", line, call, answer("timer", label, f"{receipt}, due {DAY} {due}", {"when": f"{today}{words} in the evening", "say": SAY_WHEN}), None
        yield "by its length", "after", line, call, answer("timer", label, receipt, {"runs_for": length}), None
    for line, label, at, words, right in TIMES:
        told = answer("reminder", label, f"set {DAY} 19:30:00, due {DAY} {at}:00", {"when": today + words, "say": SAY_WHEN})
        for _ in range(2):
            yield "by a time", "as it is", line, ("set_reminder", {"text": label, "time": at}), told, right


def request(line, call, told):
    body = asked(line, True)
    system = body["messages"][0]["content"]
    if system.count(AWARE) != 1:
        raise ValueError("not the talk's request: what it is aware of isn't told once")
    system = full_day.full(system.replace(AWARE, LATELY + AWARE), answers=False)
    name, args = call
    body["messages"] = [
        {"role": "system", "content": system}, *FRONT, body["messages"][-1],
        {"role": "assistant", "content": "", "tool_calls": [{"id": "call-0", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]},
        {"role": "tool", "tool_call_id": "call-0", "content": json.dumps(told, ensure_ascii=False)}]
    return {**body, "max_tokens": MOST_OUT, **json.loads(os.environ.get("EXTRA", "{}"))}


def main():
    rows, lates = [], 0
    for kind, form, line, call, told, right in plays():
        row = {"kind": kind, "form": form, "ask": line}
        try:
            message = ask(request(line, call, told))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended at {line!r}: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print(f"\n**Ended at {line!r}: two in a row had no answer.**")
                break
            continue
        lates = 0
        row["said"] = said = re.sub(r"\[[^\]]*\]", "", message.get("content") or "").strip()
        row["calls"] = [call["function"]["name"] for call in message.get("tool_calls") or []]
        plain = said.replace("’", "'")
        row["clock"] = bool(CLOCK.search(plain))
        row["right"] = bool(right and re.search(right, plain, re.I))
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | form | played | a clock time | the right one | words, in the middle |\n|---|---|---:|---:|---:|---:|")
    for kind, form in (("by its length", "before"), ("by its length", "after"), ("by a time", "as it is")):
        some = [row for row in rows if (row["kind"], row["form"]) == (kind, form)]
        words = sorted(len(row["said"].split()) for row in some)
        right = sum(row["right"] for row in some) if kind == "by a time" else "–"
        print(f"| {kind} | {form} | {len(some)} | {sum(row['clock'] for row in some)} | {right} | {words[len(words) // 2] if words else '–'} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
