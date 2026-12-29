#!/usr/bin/env python3
"""Writes the list for a "stop" over the lamp's voice, normal and softer, in day-run.py's form: `python3 -I make_far.py > far.json`.

The laptop team's wish on #13080 (8173536716, 29 Dec): the new ear finds a few soft words less, and a "stop" is a person's brake. Played on the build before it and on the
one with it, from the same loudspeaker as loud as it always is. 30 cases, some twenty minutes: fifteen as loud as one talks, fifteen 6 dB softer (`[[volm 0.75]]`, measured in three voices), by
turns, the word 3 to 6 s into a story of four sentences. Not softer: of stops 12 dB softer 1 of 15 ended its talk on the build of 29 Dec, 1:03, and "none, none" tells two ears apart no more than it helps anybody.
Read by `far.py BEFORE AFTER`. No case changes a setting. Every line is invented."""
import json

from make_list import STOPS, VOICES

SOFTER = "[[volm 0.75]] "
STORIES = ("a ferry with no captain", "a mole who loves maps", "a kettle that whistled songs", "two owls and a ladder", "a lemon tree in a tower", "a tailor for giants", "a goose on a bicycle",
           "a well that answered", "a sleepy volcano", "a button from the sea", "a fiddler and the fog", "a chimney with a view", "a bridge that was shy", "a clock without hands", "a bear at the baker's",
           "a cloud in a jar", "a snail with a letter", "a piano on a hill", "a fox who sold hats", "a door in a hedge", "a whale in a pond", "a train to the moon", "a cat with an umbrella", "a soup that sang",
           "a pirate afraid of water", "a lost left shoe", "a mountain made of cake", "a robin at the opera", "a lamp in the woods", "a postman for birds")


def cases():
    there = []
    for at, about in enumerate(STORIES):
        voice, soft = VOICES[at // 2 % 3], at % 2 == 1
        ask = f"Hey Lamp, tell me a story in four sentences yourself, out loud, right now. One about {about}."
        there.append({"id": f"far-{at + 1:02}", "row": "stop over its own voice", "kind": "stop", "lines": [f"far-{at + 1:02}{one}" for one in "ab"],
                      "say": [[0.3, ask], [0, (SOFTER if soft else "") + STOPS[at // 6 % len(STOPS)]]], "max": 45, "voices": [voice, voice], "into": 3 + at % 4, "soft": soft,
                      "begin": 5, "quiet": 3, "want": "silent, and nothing more is said"})
    return there


if __name__ == "__main__":
    print(json.dumps(cases(), indent=1, ensure_ascii=False))
