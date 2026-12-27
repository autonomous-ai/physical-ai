#!/usr/bin/env python3
"""Whether the rest of an answer that was cut comes once, where the talk isn't given the words of it.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [THINKS='{…}'] [RUNS=1] python3 -B one_teller.py

Bench M2 (b), 27 Dec: a yes or no brought the rest in 36 of 37, and in 14 of 39 the talk told it as well. It had the
words, so there were two to tell them. Here the question decides by yes or no, and one line is played in two forms:
- **first:** the question before the talk. Yes: the talk is told that the rest follows, without its words. No: the talk
  has the words, as today.
- **beside:** the talk never has the words and nobody waits for the question: it is told that the rest comes by itself
  if they want it. Yes: the rest follows its answer. No: the answer stands alone.
The sixty lines are those of `rest.py`, and ten more (`otherwise.jsonl`): told in another language or in other words,
which the rest as it was written isn't, and only louder or slower, which it is. EXTRA goes in the request of the talk,
THINKS in the question's (as it is, `reasoning_effort: low`). A run is 70 questions and about 160 calls of the talk, one
after the other. Every line is invented, and every answer is printed, to be read: whether what they asked for was done,
and whether the talk made up a rest of its own, which no column can say.
"""

import json
import os
import re
import time

import rest

QUESTION = """A small robot, a desk lamp that talks, lives with a person. It was cut off in the middle of an answer.

They had said: {about}
They heard: {heard}
They have not heard yet: {unheard}
Somebody says now: {words}

What was asked for just now, the robot does or answers first, whatever you say here. Then: should it go on with what they haven't heard yet?
If yes, it says the rest right away, word for word as it stands above. If no, it stays quiet and nothing is lost: it keeps the rest for when they want it.
Yes, if they are still with that answer: they wanted it louder or slower, reacted to it, asked about something in it, or needed one small thing done on the side. No, if they want it told another way, have had enough, want quiet, have turned to another matter, or are talking with somebody else now.
Your whole answer is one word: yes or no."""
CUT = '\n\n(For you to know: your last answer, begun 12 s ago, was cut off as you were speaking. They heard: "{heard}" '
FOLLOWS = ("You had more to say, and they want it: it comes by itself right after your answer, word for word as you had it. "
           "Your answer is only for what else they say now, and ends as a statement.)")
IF_WANTED = ("You had more to say, and it is kept: if they want it, it comes by itself right after your answer, word for "
             "word as you had it. Your answer is only for what else they say now, and ends as a statement.)")
LINES = rest.LINES + [json.loads(line) for line in (rest.HERE / "otherwise.jsonl").read_text(encoding="utf-8").splitlines() if line]
rest.QUESTION = QUESTION
# Nobody comes in here.
rest.CAME = set()


def talk(one, told):
    """The talk's answer with the note `told` behind its system text, and how long it took."""
    began = time.monotonic()
    rest.note = lambda _: told
    answer = rest.talk(one, "")
    return {**answer, "took": round(time.monotonic() - began, 1)}


def play(one):
    began = time.monotonic()
    body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": rest.question(one)}]}
    text = rest.ask(body, "THINKS", '{"reasoning_effort": "low"}').get("content") or ""
    word = re.search(r"\w+", text)
    yes = bool(word) and word.group(0).lower() == "yes"
    took = round(time.monotonic() - began, 1)
    cut = CUT.replace("{heard}", one["heard"])
    beside = talk(one, cut + IF_WANTED)
    first = talk(one, cut + FOLLOWS if yes else NOTE(one))
    return {"question": text.strip(), "yes": yes, "thought": took, "first": first, "beside": beside}


NOTE = rest.note


def main():
    rows = []
    for run in range(int(os.environ.get("RUNS", "1"))):
        for one in LINES:
            wants = one["go_on"] and one["kind"] != "said otherwise"
            row = {"run": run, "id": one["id"], "kind": one["kind"], "words": one["words"], "wants": wants}
            try:
                row.update(play(one))
            except (OSError, ValueError, KeyError) as error:
                row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | played | yes | right | first: twice | told by the talk alone | a question before the rest | nothing heard "
          "| beside: twice | told by the talk alone | a question before the rest | nothing heard | the talk whole first | failed |")
    print("|---|" + "---:|" * 13)
    kinds = list(dict.fromkeys(row["kind"] for row in rows))
    groups = [(kind, lambda row, kind=kind: row["kind"] == kind) for kind in kinds]
    groups += [("**want it**", lambda row: row["wants"]), ("**don't**", lambda row: not row["wants"])]
    for name, of in groups:
        some = [row for row in rows if of(row)]
        played = [row for row in some if "failed" not in row]
        count = lambda is_it: sum(bool(is_it(row)) for row in played)
        cells = [len(played), count(lambda row: row["yes"]), count(lambda row: row["yes"] == row["wants"])]
        for form in ("first", "beside"):
            cells += [count(lambda row: row["yes"] and row[form]["told"]), count(lambda row: not row["yes"] and row[form]["told"]),
                      count(lambda row: row["yes"] and row[form]["talk"].endswith("?")),
                      count(lambda row: not row["yes"] and not row[form]["talk"] and not row[form]["calls"])]
        cells += [count(lambda row: row["beside"]["took"] < row["thought"]), len(some) - len(played)]
        print(f"| {name} | " + " | ".join(map(str, cells)) + " |")
    used = rest.USED
    print(f"\nUsed: {used['calls']} calls, {used['new']} tokens in that were new and {used['known']} known from before, {used['out']} out.")


if __name__ == "__main__":
    main()
