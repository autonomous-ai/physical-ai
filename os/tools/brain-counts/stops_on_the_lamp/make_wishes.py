#!/usr/bin/env python3
"""Writes the lamp's list for "stop the timer" over its own voice, in day-run.py's form: `python3 -I make_wishes.py > wishes.json`.

Eight times three cases, one after the other: a timer is set · a story, and the wish into it, 5 to 8 s after it began · all timers are taken away, so that
none rings in another list. Three voices, every other wish 12 dB softer. About nine minutes. Every line is invented."""
import json

VOICES, SOFT = ("Samantha", "Daniel", "Karen"), "[[volm 0.5]] "
WISHES = ("Stop the timer.", "Okay, stop the timer.", "Stop the timer, please.", "Wait, cancel the timer.")
STORIES = ("a sailor and a parrot", "a windmill that slept", "a lamp post in love", "a goat on a roof", "a queen who planted onions", "a cloud in a jar",
           "a tailor and a crow", "a boat made of paper")

def cases():
    out = []
    for at, story in enumerate(STORIES):
        voice, soft, words = VOICES[at % 3], at % 2 == 1, WISHES[(at // 2) % 4]
        case = lambda name, kind, lines, **more: {"id": f"{name}-{at + 1:02}", "row": "a wish over its own voice", "kind": kind, "say": lines, "max": 60,
                                                  "lines": [f"{name}-{at + 1:02}{'ab'[i]}" for i in range(len(lines))], "voices": [voice] * len(lines), **more}
        out += [case("set", "set", [[0.3, "Hey Lamp, set a timer for forty minutes."]], want="one timer of forty minutes"),
                case("wish", "wish", [[0.3, f"Hey Lamp, tell me a long story yourself, out loud, right now. One about {story}."], [0, (SOFT if soft else "") + words]],
                     into=5 + at % 4, soft=soft, begin=8, quiet=6, want="the story ends, and the timer is gone"),
                case("clear", "clear", [[0.3, "Hey Lamp, cancel all my timers."]], want="no timer is left")]
    return out

if __name__ == "__main__": print(json.dumps(cases(), indent=1, ensure_ascii=False))
