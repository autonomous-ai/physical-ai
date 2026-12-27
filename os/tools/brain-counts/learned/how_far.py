#!/usr/bin/env python3
"""Does the talk go by what somebody told it last, when its list about them is older than that?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] python3 -B how_far.py

`pai-learn` writes the list between two talks, and it goes as far as the last exchange it read. The talk is told that it
is "kept up to date" and that it is newer than any older memory (`learned_note` of `mind/src/lib.rs`), also of a list
that is a day behind. Each line of `cases.jsonl` is asked in two forms:
- **today:** the note as this checkout has it.
- **dated:** the note says how far the list goes, and that what they said after that is newer (DATED).
Ten cases were told since the list, ten times the list is the newer one, with the same questions, and in four the list
says that something is only a maybe. Each has a full day of other talk around it. What stands in `told` is among what
memory recalls, under its own day; without what the lamp answered, as on the lamp since 26 December. One ordinary exchange is in front, with the day of the request.
"right" has the case's right words, and none of its wrong ones; "wrong" has a wrong one. All answers are printed, to be
read: the words only point at them. A run is 48 calls, one after the other, at most MOST_OUT tokens each. The first may
take 60 s, each other 20; one that takes longer is left out, two in a row end it, and a refusal ends it at once. Every
line is invented.
"""

import copy
import json
import os
import re
import signal
import sys
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "wishes"), str(HERE.parent / "full-day")]
import full_day  # noqa: E402
from between_us import ROOT, asked  # noqa: E402

CASES = [json.loads(line) for line in (HERE / "cases.jsonl").read_text(encoding="utf-8").splitlines() if line]
AWARE = "\n\nWhat you are aware of, from your own stream of thought"
LATELY = "\n\nWhat was said and what happened lately, oldest first:\n- 6 min ago, someone said: \"What day is it today?\"\n- 6 min ago, you said: \"It's Saturday, the twenty-sixth of December.\""
FRONT = [{"role": "user", "content": "What day is it today?"}, {"role": "assistant", "content": "It's Saturday, the twenty-sixth of December."}]
# The list was made after the last talk before today, or once they had said it all.
DATED = ("\n\nWhat you know about this person, from their own words. You wrote it down {when}. What they told you after "
         "that isn't in it: where it says otherwise, it is newer and holds. Where something from before that says otherwise, "
         "even in your own words, this list is newer and what it replaced is gone.\n- {list}")
WHEN = {"told since the list": "yesterday, Friday 25 December, at 21:10"}
ALSO = ["Is called Mira.", "Paints on Thursday evenings, and doesn't like to be asked how it went.", "Likes a warm light in the evening."]
MOST_OUT = 400
USED = {"calls": 0, "in": 0, "out": 0}


def today():
    text = (ROOT / "os/crates/mind/src/lib.rs").read_text(encoding="utf-8")
    note = re.search(r'pub fn learned_note.*?format!\(\s*"((?:[^"\\]|\\.)*)"', text, re.S).group(1)
    return re.sub(r"\\\n\s*", "", note).replace("\\n", "\n").replace("{}", "{list}")


def request(case, form):
    note = today() if form == "today" else DATED.replace("{when}", WHEN.get(case["kind"], "today at 19:15"))
    note = note.replace("{list}", "\n- ".join(ALSO + case["list"]))
    day = copy.deepcopy(full_day.DAY)
    try:
        for at, heard in case["told"]:
            full_day.DAY["entries"].append({"at": at, "kind": "exchange", "heard": heard, "said": "Okay.", "speaker": "this"})
        full_day.DAY["entries"].sort(key=lambda entry: entry["at"])
        body = asked(case["ask"], True)
        system = body["messages"][0]["content"]
        if system.count(AWARE) != 1:
            raise ValueError("not the talk's request: what it is aware of isn't told once")
        system = full_day.full(system.replace(AWARE, LATELY + AWARE), answers=False)
    finally:
        full_day.DAY.clear()
        full_day.DAY.update(day)
    system = system.replace(LATELY, note + LATELY)
    body["messages"] = [{"role": "system", "content": system}, *FRONT, body["messages"][-1]]
    return {**body, "max_tokens": MOST_OUT, **json.loads(os.environ.get("EXTRA", "{}"))}


def late(*_):
    raise TimeoutError


def ask(body):
    request_ = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "list-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, late)
    signal.alarm(20 if USED["calls"] else 60)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request_) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"]


def main():
    rows, lates = [], 0
    plays = [(run, case, form) for run in range(int(os.environ.get("RUNS", "1"))) for case in CASES for form in ("today", "dated")]
    for run, case, form in plays:
        row = {"run": run, "id": case["id"], "kind": case["kind"], "form": form, "ask": case["ask"]}
        try:
            message = ask(request(case, form))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended at {case['id']}: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print(f"\n**Ended at {case['id']}: two in a row had no answer.**")
                break
            continue
        lates = 0
        row["said"] = said = re.sub(r"\[[^\]]*\]", "", message.get("content") or "").strip()
        row["calls"] = [f"{call['function']['name']} {call['function']['arguments']}" for call in message.get("tool_calls") or []]
        plain = said.replace("’", "'")
        row["wrong"] = bool(case["wrong"] and re.search(case["wrong"], plain, re.I))
        row["right"] = bool(re.search(case["right"], plain, re.I)) and not row["wrong"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | form | played | right | wrong | neither, or a call first |\n|---|---|---:|---:|---:|---:|")
    for kind in dict.fromkeys(case["kind"] for case in CASES):
        for form in ("today", "dated"):
            some = [row for row in rows if (row["kind"], row["form"]) == (kind, form)]
            right, wrong = (sum(row[name] for row in some) for name in ("right", "wrong"))
            print(f"| {kind} | {form} | {len(some)} | {right} | {wrong} | {len(some) - right - wrong} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
