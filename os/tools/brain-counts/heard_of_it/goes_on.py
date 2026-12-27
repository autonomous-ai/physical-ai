#!/usr/bin/env python3
"""The lamp's story was cut, something else was asked and answered, and somebody says "And then?". Whom is that for?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B goes_on.py

On the lamp (28 Dec, `goon6`) two of four such lines were first taken for somebody else's and answered 2.7 s later, once nobody
else had answered them. The judge was told all that the lamp had written, "That's the end. Did you like it?" with it, of a
story of which 66 of 816 letters had been heard (`mind/src/for_me.rs`). Three ways to tell it, nothing else differs:

  whole   all that was written, as until now
  heard   what was heard of it
  cut     that, and that the lamp was cut off there

`they go on`: eleven lines for the lamp. `somebody else's`: the same kind of line, said into a talk of two people that
began after the story was cut: a mend that takes these too only moved the fault. All lines are invented.
66 calls, one word each. Two in a row without an answer end the count, a refusal at once.
Bars for `cut`: they go on 10 of 11, somebody else's 10 of 11 and no worse than `whole`."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

SRC = Path(__file__).parents[3] / "crates/mind/src"
QUESTION = (SRC / "for_me_yours.md").read_text().rstrip()
CUT = re.search(r'const CUT_THERE: &str = "(.*?)";', (SRC / "for_me.rs").read_text())[1]
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 60
USED = {"calls": 0, "in": 0, "out": 0}

# What was asked for, what was heard of it, and how it would have gone on and ended.
FOX = ("Tell me a story about a fox.", "Ooh, a fox! Okay. Once there was a fox who lived by a river, and every morning he watched",
       "the boats go by. One day a little boat came loose, and he climbed in and floated past the mill and the bridge, until the river grew wide. Then he paddled home. That's the end. Did you like it?")
BAKER = ("Tell me one about a baker.", "Once there was a baker who got up before the sun did. The whole street was dark, and only her",
         "little window glowed. One night the oven went out, and all the neighbours brought their firewood. And that is why the street smells of bread. That's the end!")
FRIDGE = ("How does a fridge work?", "A fridge doesn't make cold, it moves heat out. There's a liquid in the pipes, and",
          "a pump pushes it around. It takes the heat from inside and gives it off at the back. That's why the back of it is warm.")
RECIPE = ("How do I make pancakes?", "Take two eggs, a cup of flour and a cup of milk. Stir it until it is smooth, and then",
          "let it rest for ten minutes. Butter the pan, pour a little in, and turn it once. Enjoy them!")

# Asked in between, and its answer.
TIME, SPIDER, SUM = ("What time is it?", "Ten past four."), ("How many legs does a spider have?", "Eight!"), ("What's seven times eight?", "Fifty-six!")

GOES_ON = [(FOX, TIME, "Go on."), (FOX, SPIDER, "And then?"), (BAKER, SPIDER, "And then"), (BAKER, TIME, "Good on."),
           (FRIDGE, SUM, "Sorry. You were saying?"), (RECIPE, TIME, "Okay, and after that?"), (FOX, SUM, "Keep going, please."),
           (FRIDGE, TIME, "So, the pipes."), (BAKER, SUM, "What happened next?"), (RECIPE, SPIDER, "Continue."), (FOX, TIME, "Where were we?")]
# Two people talk since. What one of them said, and what the other says now.
OTHERS = [(FOX, TIME, "So I walked into the meeting, and my boss was already there.", "And then?"),
          (BAKER, SPIDER, "I told her I'd think about it, but honestly", "Go on."),
          (FRIDGE, SUM, "Anna, I wanted to tell you something about the flat.", "Sorry, you were saying?"),
          (RECIPE, TIME, "First I called the bank, and they put me on hold.", "Okay, and after that?"),
          (FOX, SPIDER, "And the train just stopped in the middle of nowhere.", "What happened next?"),
          (BAKER, TIME, "I could read you the rest of his letter.", "Keep going, please."),
          (FRIDGE, TIME, "He says he never got my message.", "And you believed him?"),
          (RECIPE, SUM, "Can you hand me the big bowl?", "Here you go."),
          (FOX, SUM, "We were just talking about your holiday, weren't we?", "Yes, where were we?"),
          (BAKER, SUM, "I'm not sure I should finish this story.", "Oh, go on."),
          (RECIPE, SPIDER, "Mum said the operation went well.", "Good. And now?")]


def told(way, view, first, between, talk, line):
    asked, heard, rest = first
    said = f'"{heard} {rest}"' if way == "whole" else f'"{heard}"' + (CUT if way == "cut" else "")
    # Told apart by their voices only where two people talk, as on the lamp: a line over the lamp's voice has no number.
    one = "voice A" if talk else "somebody"
    lines = [f"In view: {view}.", "Said before, oldest first:", f'- 41 s ago, {one} said: "{asked}"', f"- 24 s ago, you said: {said}",
             f'- 24 s ago, {one} said: "{between[0]}"', f'- 20 s ago, you said: "{between[1]}"']
    if talk:
        lines.append(f'- 6 s ago, voice A said: "{talk}"')
    lines.append(f'Just now, {"voice B" if talk else "somebody"} said: "{line}"')
    return "\n".join(lines)


def too_long(*_):
    raise TimeoutError


def ask(user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "goes-on-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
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
    word = re.search(r"[A-Za-z]+", reply["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def main():
    jobs = [("they go on", n, first, between, None, line) for n, (first, between, line) in enumerate(GOES_ON)]
    jobs += [("somebody else's", n, *case) for n, case in enumerate(OTHERS)]
    count, lates = {}, 0
    # The three ways side by side, so that a slow or odd minute of the model meets all of them.
    for kind, n, first, between, talk, line in jobs:
        for way in ("whole", "heard", "cut"):
            view = "two people" if talk else ("nobody", "one person")[n % 2]
            try:
                said = ask(told(way, view, first, between, talk, line))
            except urllib.error.HTTPError as error:
                print(f"**Refused ({error.code}).**")
                return count
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(json.dumps({"kind": kind, "way": way, "left out": type(error).__name__}), flush=True)
                if lates == 2:
                    print("**Two in a row had no answer.**")
                    return count
                time.sleep(60)
                continue
            lates = 0
            row = count.setdefault((kind, way), [0, 0, []])
            row[1] += 1
            if (said == "lamp") == (kind == "they go on"):
                row[0] += 1
            else:
                row[2].append(f"{line} ({said})")
    return count


if __name__ == "__main__":
    counted = main()
    print("| | whole | heard | cut |\n|---|---:|---:|---:|")
    for kind in ("they go on", "somebody else's"):
        cells = (counted.get((kind, way), (0, 0)) for way in ("whole", "heard", "cut"))
        print(f"| {kind} | " + " | ".join(f"{cell[0]} of {cell[1]}" for cell in cells) + " |")
    for (kind, way), (_, _, wrong) in counted.items():
        if wrong:
            print(f"wrong, {kind}, {way}: {' · '.join(wrong)}")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")
