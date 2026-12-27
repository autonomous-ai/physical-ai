#!/usr/bin/env python3
"""Somebody says "What did you say?" over an answer: do they want its rest, or all of it once more?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B said_again.py

Whether they want the rest is asked before the talk answers (`mind/src/rest.rs`). A yes here would say the rest, and
`say_again`, which has all of it from the beginning, would never be called, or the end would be heard twice.
- **1. The question as it stands** (`mind/src/rest.md`), of twenty: twelve want all of it once more and get a "no"; two
  each say "Go on." and "And then?" and get a "yes"; four have had enough or ask the time, a "no". The lines are
  Hearing's (`talk/say_again.py`, WHICH=cut), over other answers, each cut after its first third.
- **Bar: 11 of 12, and 7 of the other 8.** If it is met the run ends here, with 20 calls.
- **2. If not:** the same twenty with one more thing in the question's "no": WITH. If that meets the bar, also the sixty
  lines the question was made on (`talk/go-on-forty.jsonl`), as it may lose none of those: 57 of 60. At most 100 calls.
- **WHICH=first: the second question instead** (`mind/src/rest_first.md`), 20 calls: is there anything to do or answer
  before the rest? With a yes the talk answers "What did you say?" itself, and the rest follows: they hear all of it.
  The twelve want a "yes", and so does "what time is it?"; "Go on." and "And then?" a "no". To "that's enough" the first
  question says no, so this one's answer is printed and not counted. **Bar: 11 of 12, and 5 of the other 6.**

The first part was played on 27 Dec: 0 of 12 as it stands. With the sentence 12 of 12, and 54 of the sixty.
Short questions, one after the other, let think a little (THINKS, as it is `reasoning_effort: low`), with a limit on
the answer and no second try. The first call may take 60 s, each other 20. A late one is left out, two in a row or a
refusal end the run. Every line is invented, and every answer is printed.
"""

import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
QUESTION = (HERE.parents[2] / "crates/mind/src/rest.md").read_text(encoding="utf-8").rstrip().replace("{since}\n", "")
SIXTY = [json.loads(line) for line in (HERE.parent / "talk/go-on-forty.jsonl").read_text(encoding="utf-8").splitlines() if line]
NO = "No, if they want it told another way, "
WITH = "No, if they want to hear again what it said, or want it told another way, "
ANSWERS = [
    ("Tell me a story.", "There was a village at the end of a long road. Every evening a woman walked down to the river with an empty basket. The children asked her what it was for. She said it was for whatever the water would bring. One night it brought a shoe, the next a wooden spoon. And after a year she had enough for a whole kitchen."),
    ("Why is the sky blue?", "Sunlight has every colour in it. The air scatters the blue far more than the red, so blue comes at you from everywhere. In the evening the light has a longer way, and mostly red is left."),
    ("How do I get wax off a table?", "Let it go hard first, or put some ice on it. Then lift it off with a plastic card. What's left comes off with a warm cloth and a drop of soap."),
    ("What should I pack for two days in the hills?", "A warm layer, a rain jacket and shoes that have seen a hill before. Water and something salty. And a small torch, as it's dark by six."),
    ("How does a fridge work?", "It doesn't make cold, it carries heat out. A liquid turns to gas inside and takes the warmth along. At the back it gives it off again, so it's warm there."),
    ("How do I fall asleep faster?", "Same time every night, that helps most. Keep the room cool and the phone outside it. And if you lie awake for long, get up for a while."),
]
ALL = ["What did you say?", "Sorry, say that again?", "Wait, what was that? From the start, please."]
OTHER = [("Go on.", True), ("And then?", True), ("Okay, thanks, that's enough.", False), ("What time is it?", False)]
MOST_OUT = 1000
FIRST_S, WITHIN_S = 60, 20
USED = {"calls": 0, "in": 0, "out": 0}


def cut(answer):
    words = answer.split()
    return " ".join(words[: len(words) // 3]), " ".join(words[len(words) // 3:])


def twenty():
    lines = [("all of it", ALL[at % 3], False, ANSWERS[(at + at // 3) % 6]) for at in range(12)]
    lines += [("something else", *OTHER[at % 4], ANSWERS[(at + at // 4) % 6]) for at in range(8)]
    for kind, words, wants, (about, answer) in lines:
        heard, unheard = cut(answer)
        yield {"kind": kind, "words": words, "go_on": wants, "asked": about, "heard": heard, "unheard": unheard}


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def filled(question, one):
    for place, told in (("{about}", "asked"), ("{heard}", "heard"), ("{unheard}", "unheard"), ("{words}", "words")):
        question = question.replace(place, quoted(one[told]))
    return question


def too_long(*_):
    raise TimeoutError


def ask(text):
    body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": text}], "max_tokens": MOST_OUT,
            **json.loads(os.environ.get("THINKS", '{"reasoning_effort": "low"}'))}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "said-again-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"].get("content") or ""


def play(form, question, lines):
    """The lines as answered, and whether the run goes on."""
    rows, lates = [], 0
    for one in lines:
        row = {"form": form, "kind": one["kind"], "words": one["words"]}
        began = time.monotonic()
        try:
            said = ask(filled(question, one))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**")
            return rows, False
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("\n**Ended: two in a row had no answer.**")
                return rows, False
            continue
        lates = 0
        word = re.match(r"[\W_]*(yes|no)\b", said, re.I)
        row.update(answer=word.group(1).lower() if word else said[:40], took=round(time.monotonic() - began, 1))
        # Without a clear yes the rest isn't said: on the lamp that is a "no". To the second question it is a yes.
        row["right"] = (row["answer"] == "yes" or "second" in form and row["answer"] != "no") == one["go_on"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    return rows, True


def right(rows, kind=None):
    return sum(row["right"] for row in rows if kind in (None, row["kind"]))


def meets(rows):
    return right(rows, "all of it") >= 11 and right(rows, "something else") >= 7


def second():
    question = (HERE.parents[2] / "crates/mind/src/rest_first.md").read_text(encoding="utf-8").rstrip()
    lines = [{**one, "kind": "enough" if "enough" in one["words"] else one["kind"],
              "go_on": one["words"] not in ("Go on.", "And then?")} for one in twenty()]
    return play("the second question", question, lines)[0]


def main():
    if os.environ.get("WHICH") == "first":
        return tell(second())
    if QUESTION.count(NO) != 1:
        raise SystemExit("the question isn't the one this was written for")
    with_it = QUESTION.replace(NO, WITH)
    rows, goes_on = play("as it stands", QUESTION, twenty())
    if goes_on and not meets(rows):
        new, goes_on = play("with it", with_it, twenty())
        rows += new
        if goes_on and meets(new):
            rows += play("with it, the sixty", with_it, SIXTY)[0]
    tell(rows)


def tell(rows):
    print("\n| | played | right | took, in the middle |\n|---|---:|---:|---:|")
    for form in dict.fromkeys(row["form"] for row in rows):
        of = [row for row in rows if row["form"] == form]
        for kind in (("all of it", "something else") if "sixty" not in form else (None,)):
            some = [row for row in of if kind in (None, row["kind"])]
            took = sorted(row["took"] for row in some)
            if some:
                print(f"| {form}{', ' + kind if kind else ''} | {len(some)} | {right(some)} | {took[len(took) // 2]} s |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
