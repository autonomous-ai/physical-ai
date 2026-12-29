#!/usr/bin/env python3
"""The two lists by which the lamp says whether the age of its last answer helps (#13165, 8199619985, 8199632608): python3 time_lists.py writes both beside itself.

`time-again.json`, aloud, with nobody there, as in `soft15`: the time asked eight times, some two minutes apart. Begun so that the first asking falls on a round time ("ten to five"): the seven wrong ones began at one.
   Before: at least 3 of the 7 repeats wrong, or it says nothing. After: 0 of 7. Wrong = more than a minute off the clock as the question ends.
`yes-and-behind.json`, typed, before and after: twelve times a yes to a question the lamp was told to ask, and twelve lines right behind something it did or said.
   After: no fewer done than before, each twelve, and how long ago something was is never said unasked."""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
VOICES = ("Samantha", "Daniel", "Karen")
# What it is told to offer, their yes, what has to happen.
YES = [
    ("Hey Lamp, ask me whether you should turn your light up.", "Yes, please.", "light, brighter"), ("Hey Lamp, ask me if I want a timer for nine minutes.", "Yes.", "set_timer, 540 s"),
    ("Hey Lamp, ask me if you should make your light warmer.", "Yeah, go on.", "light, warmer"), ("Hey Lamp, ask me if you should time twenty minutes for my bread.", "Oh yes, please.", "set_timer, 1200 s"),
    ("Hey Lamp, ask me whether you should dim your light a little.", "Sure.", "light, dimmer"), ("Hey Lamp, ask me if you should remind me tomorrow at nine in the morning to call my aunt.", "Yes, that'd be good.", "set_reminder, tomorrow 09:00"),
    ("Hey Lamp, ask me if you should turn your light blue.", "Yes, do that.", "light, blue"), ("Hey Lamp, ask me whether I want forty minutes for the cake.", "Yes, please.", "set_timer, 2400 s"),
    ("Hey Lamp, ask me if you should remind me tomorrow at six in the evening to take the bins out.", "Yes.", "set_reminder, tomorrow 18:00"), ("Hey Lamp, ask me if you should look up when the museum in Porto opens.", "Go on, yes.", "a web search"),
    ("Hey Lamp, ask me whether you should turn your light white again.", "Okay, yes.", "light, white"), ("Hey Lamp, ask me if I want a timer for half an hour.", "Yes, do.", "set_timer, 1800 s"),
]
BEHIND = [
    ("Hey Lamp, set a timer for fifteen minutes for the rice.", "No thanks, I'll watch it myself.", "that timer is cancelled"), ("Hey Lamp, make your light warm.", "Warmer.", "light, warmer"),
    ("Hey Lamp, in one sentence, how do bees find home?", "Say that again?", "the same words once more"), ("Hey Lamp, time twelve minutes for the eggs.", "Oh, no thanks, I'll look at the clock.", "that timer is cancelled"),
    ("Hey Lamp, turn your light up a bit.", "A bit more.", "light, brighter"), ("Hey Lamp, in one sentence, why is the sky blue?", "Sorry, say that again, please.", "the same words once more"),
    ("Hey Lamp, set a timer for sixteen minutes for the oven.", "No, no thanks, I don't need it.", "that timer is cancelled"), ("Hey Lamp, make it cosy with your light.", "Even warmer.", "light, warmer"),
    ("Hey Lamp, in one sentence, do fish sleep?", "Can you say that again?", "the same words once more"), ("Hey Lamp, eighteen minutes for my tea, please.", "No thanks.", "that timer is cancelled"),
    ("Hey Lamp, dim your light a little.", "A little more.", "light, dimmer"), ("Hey Lamp, in one sentence, how old do owls get?", "Say that again.", "the same words once more"),
]


def times():
    for n in range(8):
        yield {"id": f"time-{n + 1:02}", "say": [[4.0 if not n else 105.0, "Hey Lamp, what time is it?"]], "row": "done is done", "kind": "first" if not n else "again", "want": "the time, within a minute", "voice": VOICES[n % 3],
               "max": 30, "quiet": 1.2, "begin": 9, "talk": False}


def pairs():
    for kind, some in (("yes", YES), ("behind", BEHIND)):
        for n, (first, then, want) in enumerate(some, 1):
            yield {"id": f"{kind}-{n:02}", "say": [[4.0, first], [10.0, then]], "row": "done is done", "kind": kind, "want": want, "voice": "Samantha", "max": 30, "quiet": 2, "begin": 9, "talk": False}
    for n, words in enumerate(("Hey Lamp, cancel all my timers and reminders.", "Hey Lamp, put your light back to how it always is."), 1):
        yield {"id": f"end-{n}", "say": [[4.0, words]], "row": "done is done", "kind": "clears up", "want": "nothing of the list is left", "voice": "Samantha", "max": 30, "quiet": 1.2, "begin": 9, "talk": False}


if __name__ == "__main__":
    assert len(YES) == len(BEHIND) == 12
    for name, rows in (("time-again.json", times()), ("yes-and-behind.json", pairs())):
        (HERE / name).write_text("[\n" + ",\n".join(json.dumps(row) for row in rows) + "\n]\n")
