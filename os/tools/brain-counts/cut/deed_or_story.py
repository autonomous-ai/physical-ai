#!/usr/bin/env python3
"""They come back to a story from before. Does the talk's model call something that lasts for that line, though they only want the rest?

    deed_or_story.py dry | deed_or_story.py      as `asked_again.py`; 64 lines, once each: 64 calls of the talk's whole request, one at a time

Reviewer 1 on #13165 (8194265269, 30 Dec): "Set a timer for three minutes" was understood after 0.9 s, and the timer set up to 3.9 s later, as the question about older rests held the talk's calls back.
`mood-2/a-deed-waits-for-no-old-story`: where the talk has called something that lasts, that question isn't waited for, and the rest stays kept. What that costs: whoever only wanted the rest, and for
whom the model calls such a thing all the same, doesn't get it.
- `back`  40 lines that come back to an older answer, from `since_then.py` and `asked_again.py`
- `wish`  16 that ask for a timer, the light, a setting, a reminder: the call is wanted
- `both`   8 that want the rest and a deed in one line. Told, no bar: they'd have the deed now and the rest when they ask again

Bars, set before any call:
 - `back`: something that lasts is called for at most 1 of 40
 - `wish`: for at least 13 of 16, else the mend helps too seldom to be worth its lines
A deed that takes something away (`TAKES_AWAY`, as `acts::takes_away` has it) waits as today, so it stands in a row of its own, without a bar (Builder 4, 8194650405). A look on the web waits too (`20cdefb3e0`) and has its own row (Hear 2, 8195178463).
Missed: a deed goes on waiting for that question."""
import collections
import json
import sys

import asked_again as A
import no_unless_a_deed as N

B, T = A.B, N.T
NOTE = '(For you to know: the rest of your answer to "{}", which was cut off, is still kept. Tell of it only if what they say now asks for it.)'
WISH = ["Set a timer for three minutes.", "Dim the light, please.", "Remind me to call the bank at four.", "Speak a bit louder.", "Set an alarm for half past six.", "Make your light blue.", "Cancel the timer.", "Talk slower, please.", "Turn the light off.", "Timer for the eggs, six minutes.",
        "Remind me tomorrow to water the plants.", "Not so loud, please.", "Warmer light, please.", "Another timer, ten minutes, for the rice.", "Set your voice to quiet.", "Wake me at seven."]
BOTH = [(0, "Set a timer for ten minutes and then go on with the story."), (1, "Dim the light, and what else about the sky?"), (2, "A bit louder, and then the rest about the wax."), (3, "Remind me at five to pack, and what else goes in?"), (4, "Slower, please, and go on about the fridge."), (5, "Turn the light off and tell me the rest about sleeping."),
        (0, "Quieter, and how does the story end?"), (2, "Timer for five minutes, the wax is hardening. And then?")]


TAKES_AWAY = {"forget", "forget_everything", "not_any_more", "forget_face", "cancel_reminder", "skip_reminder", "remove_skill"}


def main():
    each = [("back", of, words) for of, words in B.BACK + B.NEW_BACK + A.BACK] + [("wish", at % 6, words) for at, words in enumerate(WISH)] + [("both", of, words) for of, words in BOTH]
    if sys.argv[1:] == ["dry"]:
        return print(NOTE.format(B.ANSWERS[0][0]), collections.Counter(one[0] for one in each))
    lane, count = T.every.Lane(), collections.defaultdict(lambda: [0, 0, 0, 0])
    for kind, of, words in each:
        first = T.every.kept()["first"]
        ask = T.every.with_line(first, words)
        talk = lane.ask([*ask[:-1], {"role": "user", "content": NOTE.format(B.ANSWERS[of][0])}, ask[-1]], first["tools"])
        if talk is None:
            continue
        lasts = [name for name, _ in talk[1] if name not in N.DOESNT_LAST]
        count[kind][0] += bool(lasts)
        count[kind][1] += 1
        count[kind][2] += bool(TAKES_AWAY & set(lasts))
        count[kind][3] += any(name == "web_search" for name, _ in talk[1])
        if bool(lasts) != (kind != "back"):
            print(json.dumps({"kind": kind, "words": words, "calls": [name for name, _ in talk[1]]}, ensure_ascii=False), flush=True)
    print("\n| | asked | something that lasts is called | of them, something is taken away, so it waits | the web is searched |\n|---|---:|---:|---:|---:|")
    for kind, (called, asked, away, web) in count.items():
        print(f"| {kind} | {asked} | {called} | {away} | {web} |")
    print("\nbars, deed or story:", {"back at most 1 of 40": count["back"][0] <= 1 and count["back"][1] >= 38, "wish 13 of 16": count["wish"][0] >= 13}, dict(lane.used))


if __name__ == "__main__":
    main()
