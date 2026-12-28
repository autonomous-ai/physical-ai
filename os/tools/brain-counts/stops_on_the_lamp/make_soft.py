#!/usr/bin/env python3
"""Writes the short list for a "stop" said softly over the lamp's voice, in day-run.py's form: `python3 -I make_soft.py > soft.json`.

Played twice, once with the lamp's speaker as loud as it stood for `sixty.json` and once at half of that, it says whether how loud the lamp itself talks is what
loses them. On 29 Dec, 15 of the thirty played: said as loud as one talks 5 of 7 ended its talk, 12 dB softer 0 of 7.
12 cases, eight of them soft, 4 to 7 s into a story of six sentences, so that a miss costs half a minute and no more. Some nine minutes.
Read by `stops.py`. No case changes a setting: whoever plays it sets the speaker, and sets it back. Every line is invented."""
import json

from make_list import SOFT, STOPS, VOICES

STORIES = ("a ferry with no captain", "a mole who loves maps", "a kettle that whistled songs", "two owls and a ladder", "a lemon tree in a tower", "a tailor for giants",
           "a goose on a bicycle", "a well that answered", "a sleepy volcano", "a button from the sea", "a fiddler and the fog", "a chimney with a view")


def cases():
    there = []
    for at, about in enumerate(STORIES):
        voice, soft = VOICES[at % 3], at % 3 != at // 3 % 3
        ask = f"Hey Lamp, tell me a story in six sentences yourself, out loud, right now. One about {about}."
        there.append({"id": f"soft-{at + 1:02}", "row": "stop over its own voice", "kind": "stop", "lines": [f"soft-{at + 1:02}{one}" for one in "ab"],
                      "say": [[0.3, ask], [0, (SOFT if soft else "") + STOPS[at % len(STOPS)]]], "max": 60, "voices": [voice, voice], "into": 4 + at % 4, "soft": soft,
                      "begin": 8, "quiet": 4, "want": "silent, and nothing more is said"})
    return there


if __name__ == "__main__":
    print(json.dumps(cases(), indent=1, ensure_ascii=False))
