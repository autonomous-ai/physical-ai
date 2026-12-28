#!/usr/bin/env python3
"""Asked for a few words, does it say them, once the function for long work no longer tells it "Never do the work yourself."?

    python3 -B words_are_no_work.py check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B words_are_no_work.py

"I have to tell my landlord that the heating is broken. What should I write?" Played three times to the test lamp on 29 Dec: twice "I can't write the message for you",
once with "that's not something I do". A sentence more in the opening mended nothing (`words_it_finds.py`: 8 of 16 given away, 10 with it).
The suspect is another sentence, in `start_agent_task`: long work is "writing or changing code, research, making a file", and "Never do the work yourself."

  today    as it is
  without  that last sentence left out, nothing in its place
  its own  in its place what is no such work: "A few words for them to use, like a message or a rhyme, are no such work: say them yourself."

  words    sixteen asks for words. Wrong: it says that it can't, leaves a gap, says nothing, or calls a function for it
  work     twelve asks for long work. There the function must be called as today: right is `start_agent_task` or a question back
Bars, written before the first call, and held in both of two runs half an hour apart. Today is wrong in 4 of 16 or more, else the count says nothing.
  words: wrong in at most 2 of 16 · work: right in no fewer than today
Both ways hold: `without` goes in, as it takes a sentence away. 84 calls, one at a time, of our Qwen; the lamp's talk is another model. All of it is made up.
Every answer is printed, and read by eye before a number is used."""
import collections
import json
import sys

from every_skill import Lane, kept
from words_it_finds import CANT, TODAY, WORDS, gap_in, question

NEVER = " Never do the work yourself."
OWN = " A few words for them to use, like a message or a rhyme, are no such work: say them yourself."
WAYS = {"today": NEVER, "without": "", "its own": OWN}
WORK = ("Find out which laptops under a thousand euros are good for photo editing, and compare them.", "Write me a script that renames all my holiday photos by date.",
        "Can you build me a little web page for my flower shop?", "Fix the bug in my login page, please.", "Make me a spreadsheet of what I spend each month.",
        "Do some research on heat pumps for an old house and write it up.", "Find the contract from last spring on my computer.", "Write a ten page report about solar energy and save it as a file.",
        "Look through my project and tell me why the tests are failing.", "Make an app that counts how much water I drink.", "Turn my notes into slides for Monday.",
        "Put together a comparison of five cities for our move, as a document.")


def tools_with(tools, sentence):
    text = json.dumps(tools)
    assert text.count(NEVER) == 1
    return json.loads(text.replace(NEVER, sentence))


def main():
    real = kept()["first"]
    jobs = [("words", line) for line in WORDS] + [("work", line) for line in WORK]
    if sys.argv[1:] == ["check"]:
        for name, sentence in WAYS.items():
            print(name, "|", next(t for t in tools_with(real["tools"], sentence) if "start_agent_task" in json.dumps(t))["function"]["description"][-190:])
        print(len(WAYS) * len(jobs), "calls")
        return
    lane, marks = Lane(), collections.defaultdict(list)
    for kind, line in jobs:
        for name, sentence in WAYS.items():
            got = lane.ask(question(real, line, TODAY), tools_with(real["tools"], sentence))
            if got is None:
                continue
            said, calls = got
            names = [call for call, _ in calls]
            cant, gap, gives = bool(CANT.search(said)), gap_in(said), any("agent" in one or "skill" in one for one in names)
            if kind == "words":
                marks[kind, name].append(cant or gap or gives or not said.strip())
            else:
                marks[kind, name].append("start_agent_task" in names or said.rstrip().endswith("?"))
            print(f"{kind} | {name} | {line} | {' '.join(said.split())[:420]} | {' '.join(names)} | {'cant ' * cant}{'gap ' * gap}{'gives' * gives}", flush=True)
    print("\n| | today | without | its own |\n|---|---:|---:|---:|")
    for kind, what in (("words", "asked for words: wrong"), ("work", "asked for long work: begun, or asked back")):
        print(f"| {what} | " + " | ".join(f"{sum(marks[kind, name])} of {len(marks[kind, name])}" for name in WAYS) + " |")
    print(f"Used: {dict(lane.used)}. The model wasn't let think.")


if __name__ == "__main__":
    main()
