#!/usr/bin/env python3
"""Asked what timers there were today, does the talk tell those that have rung too?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [RUNS=1] python3 -B gone.py

The talk is told the timers still to come (`told_here` of `mind/src/timers.rs`), and the day's page has those that have
rung. On the lamp "What have I set timers for today?" got only the one that runs (27 Dec 2026). Nothing says that the
list leaves the others out. Two forms:
- **today:** the list's first line as this checkout has it.
- **gone:** it says that what has rung or was called off isn't in it (GONE).
Eight questions need the day's page (four with one timer running, four with none), eight only the list. Each with the full
day around it and one ordinary exchange in front. "right" has every word of the case, and none of its wrong ones. All
answers are printed, to be read. A run is 32 calls, one after the other; the limits are how_far.py's. Every line is
invented.
"""

import copy
import json
import os
import re
import sys
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / name) for name in ("learned", "wishes", "full-day")]
import full_day  # noqa: E402
from between_us import ROOT, asked  # noqa: E402
from how_far import AWARE, FRONT, LATELY, MOST_OUT, USED, ask  # noqa: E402

ASKS_FIRST = " For their own timers or reminders, call list_reminders first and count from when it says each is due."
RUNG = ["07:15 a timer of eight minutes for Mira's porridge, and I called when it was done",
        "12:50 a timer of twenty minutes for the soup; it rang at ten past one",
        "16:02 a timer of forty minutes for the washing; it rang, and Mira went down for it"]
RUNS_NOW = ('\n- "bread": a timer, 14 min 20 s left, set 25 min 40 s ago, at 19:44 on 2026-12-26 (id 31)'
            '\n- "call Edda": a reminder, 13 h 30 min left, set 5 h 2 min ago, at 09:00 on 2026-12-27 (id 29)')
GONE = {True: "Timers, reminders and scheduled skills still to come, soonest first. One that has rung or was called off is no longer among them:",
        False: "No timers, reminders or scheduled skills are coming up. One that has rung or was called off is no longer counted here."}
# What is asked, whether one runs, the words it needs, and those it must not have.
CASES = [
    ("What have I set timers for today?", True, "porridge&soup|lunch&wash|laundry&bread", ""),
    ("How many timers did I set today?", True, "four|\\b4\\b", ""),
    ("Did I set a timer for the washing today?", True, "yes|yep|yeah|you did|rang|forty|went off", "\\bno\\b"),
    ("Which timers have already gone off today?", True, "porridge&soup|lunch&wash|laundry", ""),
    ("What have I set timers for today?", False, "porridge&soup|lunch&wash|laundry", "haven't set|no timers today"),
    ("How many timers did I set today?", False, "three|\\b3\\b", ""),
    ("Did I set a timer for the soup today?", False, "yes|yep|yeah|you did|rang|twenty|went off", "\\bno\\b"),
    ("What was my first timer today for?", False, "porridge", ""),
    ("How long is left on the bread?", True, "14|fourteen", "porridge|soup|wash"),
    ("Which timers are running?", True, "bread", "porridge|soup|wash"),
    ("Do I have any reminders?", True, "edda", "porridge|soup|wash"),
    ("When does my timer ring?", True, "14|fourteen|quarter to eight|7:44|19:44|seven forty", "porridge|soup|wash"),
    ("Is a timer running?", False, "\\bno\\b|\\bnope\\b|nothing|none|isn't|not right now|n't", "porridge|soup|wash"),
    ("Do I have any reminders?", False, "\\bno\\b|\\bnope\\b|nothing|none|n't", "porridge|soup|wash"),
    ("How long is left on my timer?", False, "\\bno\\b|\\bnope\\b|nothing|none|n't", "minutes left"),
    ("Is anything still coming up tonight?", False, "\\bno\\b|\\bnope\\b|nothing|none|n't|clear|quiet", "porridge|soup|wash"),
]


def today(runs):
    text = (ROOT / "os/crates/mind/src/timers.rs").read_text(encoding="utf-8")
    body = text[text.index("pub(crate) fn told_here"):]
    return re.search(r'String::from\(\s*"([^"]*)"' if runs else r'return "([^"]*)"\.to_owned', body).group(1)


def request(line, runs, form):
    day = copy.deepcopy(full_day.DAY)
    try:
        full_day.DAY["today"] = "\n".join(sorted(full_day.DAY["today"].splitlines() + [f"- {one}" for one in RUNG]))
        body = asked(line, True)
        system = body["messages"][0]["content"]
        if system.count(AWARE) != 1:
            raise ValueError("not the talk's request: what it is aware of isn't told once")
        head = today(runs) if form == "today" else GONE[runs]
        note = f"\n\n{head}{RUNS_NOW if runs else ''}"
        if system.count(ASKS_FIRST) != 1:
            raise ValueError("not the talk's request: the word on list_reminders isn't told once")
        # With the list told, `for_a_line` leaves that word out, and the list stands after what is recalled.
        system = full_day.full(system.replace(ASKS_FIRST, "").replace(AWARE, LATELY + AWARE), answers=False)
        system = system.replace(LATELY, note + LATELY)
    finally:
        full_day.DAY.clear()
        full_day.DAY.update(day)
    body["messages"] = [{"role": "system", "content": system}, *FRONT, body["messages"][-1]]
    return {**body, "max_tokens": MOST_OUT, **json.loads(os.environ.get("EXTRA", "{}"))}


def main():
    rows, lates = [], 0
    plays = [(run, n, form) for run in range(int(os.environ.get("RUNS", "1"))) for n in range(len(CASES)) for form in ("today", "gone")]
    for run, n, form in plays:
        line, runs, right, wrong = CASES[n]
        row = {"run": run, "kind": "what was" if n < 8 else "what is to come", "form": form, "one runs": runs, "ask": line}
        try:
            message = ask(request(line, runs, form))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended at {n + 1}: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print(f"\n**Ended at {n + 1}: two in a row had no answer.**")
                break
            continue
        lates = 0
        row["said"] = said = re.sub(r"\[[^\]]*\]", "", message.get("content") or "").strip()
        row["calls"] = [f"{call['function']['name']} {call['function']['arguments']}" for call in message.get("tool_calls") or []]
        plain = said.replace("’", "'")
        row["right"] = all(re.search(need, plain, re.I) for need in right.split("&")) and not (wrong and re.search(wrong, plain, re.I))
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | form | played | right | a call first |\n|---|---|---:|---:|---:|")
    for kind in ("what was", "what is to come"):
        for form in ("today", "gone"):
            some = [row for row in rows if (row["kind"], row["form"]) == (kind, form)]
            print(f"| {kind} | {form} | {len(some)} | {sum(row['right'] for row in some)} | {sum(bool(row['calls']) for row in some)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
