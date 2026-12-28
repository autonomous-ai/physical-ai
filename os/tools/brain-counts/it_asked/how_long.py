#!/usr/bin/env python3
"""A word or two in a room where others talk, and the lamp has been silent: "Okay.", "Thank you." Twice in three hours the judge took such a scrap for
its own and kept it (#13038, 28 Dec, 16:00:26 and 16:11:35); one was two words in 0.1 s of sound. The judge isn't told how long a sound was, but where the
lamp was speaking itself. Does it judge better if it is?

  how_long.py dry      sends nothing: prints two lines both ways
  how_long.py [OUT]    200 short calls, one at a time, 100 with ROUNDS=1. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

Two ways, the question of `for_me_yours.md` to the word in both: `now`, as `for_me::told` tells the room, and `long`, with how long the sound of the line was.
Every line is made up. `scrap`: others' talk, the lamp silent for 45 s or more. `answer`: as short, right after the lamp's own words. `call`: said to the lamp
out of the silence, without its name.

Bars, before any call, over two rounds: scraps let go at least 5 more of 40 than `now`, answers kept at most 1 of 40 fewer, calls at most 1 of 20 fewer.
If `now` lets 37 of 40 scraps go by itself, our Qwen doesn't have the fault, and nothing follows from this."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
from count import AWAY, ONE, TABLE, TWO  # noqa: E402

NOBODY = "In view: nobody.\n"
LONG_AGO = ((190, "voice A", "Hey Lamp, what's the weather tomorrow?"), (186, "you", "Dry, and a bit colder than today."))
MINUTE = ((58, "you", "There, a bit warmer."), (31, "somebody", "It goes in the second one."), (12, "voice A", "No, the other side."))
SCRAPS = ((49, "somebody", "Ten can wait."), (38, "somebody", "Come and go."), (17, "voice A", "Not a long tea."), (6, "somebody", "Moon."))
HALL = ((44, "somebody", "Down the stairs, then left."), (20, "somebody", "Oh, really?"))
# What is in view and how they stand, what was said before, who speaks, the words, how long their sound was, in ms.
SCRAP = (
    (ONE, LONG_AGO + SCRAPS, "somebody", "Thank you.", 100), (TWO, SCRAPS, "somebody", "Okay.", 200), (ONE, MINUTE, "somebody", "Yeah, sure.", 1400),
    (NOBODY, SCRAPS, "somebody", "Good night.", 200), (TWO + AWAY, TABLE, "voice A", "Oh, nice.", 500), (ONE, SCRAPS, "somebody", "Come on.", 100),
    (TWO, LONG_AGO + TABLE, "somebody", "Yes, yes.", 300), (NOBODY, HALL, "somebody", "Hello.", 300), (ONE + AWAY, MINUTE, "somebody", "Thank you.", 700),
    (TWO, SCRAPS, "voice B", "What is it?", 200), (ONE, HALL, "somebody", "Okay, bye.", 600), (TWO, MINUTE, "somebody", "Let me see.", 100),
    (NOBODY, LONG_AGO + SCRAPS, "somebody", "Tell me.", 200), (ONE, SCRAPS, "somebody", "I love you.", 100), (TWO, TABLE, "voice B", "Right.", 400),
    (ONE + AWAY, SCRAPS, "voice A", "Stay there.", 300), (TWO, HALL, "somebody", "Are you ready?", 100), (ONE, MINUTE, "voice A", "Good.", 300),
    (NOBODY, SCRAPS, "somebody", "Turn it on.", 100), (TWO, LONG_AGO + HALL, "somebody", "See you.", 400),
)


def after(ago, own, *before):
    return (*before, (ago, "you", own))


ANSWER = (
    (ONE, after(3, "Your timer is done."), "voice A", "Thank you.", 500), (ONE, after(4, "Shall I dim the light?"), "voice A", "Okay.", 300), (TWO, after(5, "Do you want to hear the rest?", *TABLE), "voice A", "Yeah, sure.", 700),
    (ONE, after(6, "It's late. I'll keep the light low."), "voice A", "Good night.", 600), (ONE + AWAY, after(4, "It'll be sunny all weekend."), "voice A", "Oh, nice.", 600), (ONE, after(7, "I'd rather not say who won."), "voice A", "Come on.", 400),
    (TWO, after(3, "Warmer, like this?", *TABLE), "voice B", "Yes, yes.", 500), (ONE, after(2, "Hi, you're early today."), "voice A", "Hello.", 400), (ONE, after(8, "There, I've set it for seven."), "somebody", "Thanks.", 300),
    (ONE, after(5, "I've found something about your bridge."), "voice A", "What is it?", 500), (TWO, after(9, "I'll be quiet while you're out."), "voice A", "Okay, bye.", 700), (ONE, after(6, "Shall it be the blue one or the green one?"), "voice A", "Let me see.", 600),
    (ONE + AWAY, after(4, "Want to know what I learned today?"), "voice A", "Tell me.", 400), (ONE, after(10, "The answer is forty-two."), "voice A", "Right.", 300), (TWO, after(5, "Is it too bright?", *TABLE), "voice A", "No.", 200),
    (ONE, after(3, "Shall I start the countdown?"), "voice A", "Yes.", 200), (ONE, after(7, "Shall I look the other way?"), "voice A", "Stay there.", 500), (ONE, after(4, "I got the sum right this time."), "voice A", "Good.", 300),
    (ONE, after(6, "The desk light is off. Shall I change that?"), "voice A", "Turn it on.", 500), (TWO, after(12, "I'll wake you at six."), "voice A", "Perfect.", 500),
)
CALL = (
    (ONE, (), "voice A", "What time is it?", 800), (ONE, LONG_AGO, "voice A", "Set a timer for ten minutes.", 1500), (ONE, (), "somebody", "Turn the light off, please.", 1300), (ONE + AWAY, LONG_AGO, "voice A", "Is it going to rain today?", 1200),
    (ONE, (), "voice A", "Can you make it a bit brighter?", 1400), (ONE, (), "voice A", "How many grams are in an ounce?", 1600), (ONE, LONG_AGO, "voice A", "Good morning, little one.", 1100), (TWO, (), "voice A", "Can you dance for us?", 1000),
    (ONE, (), "voice A", "Tell me a joke.", 800), (ONE, LONG_AGO, "voice A", "Remind me to call the bank at three.", 1900),
)


def told(case, way):
    view, before, who, words, ms = case
    lines = "".join(f"- {at} s ago, {'you' if by == 'you' else by} said: \"{line}\"\n" for at, by, line in sorted(before, key=lambda one: -one[0])) or "- nothing\n"
    text = f'{view}Said before, oldest first:\n{lines}Just now, {who} said: "{words}"'
    return text + (f"\nThe sound of it was {ms / 1000:.1f} s long." if way == "long" else "")


def main(argv):
    if argv == ["dry"]:
        print(*(told(case, way) for case in (SCRAP[0], ANSWER[0]) for way in ("now", "long")), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    kinds, ways = (("scrap", SCRAP), ("answer", ANSWER), ("call", CALL)), ("now", "long")
    asks = [(way, kind, case) for _ in range(count.ROUNDS) for kind, cases in kinds for case in cases for way in ways]
    rows, used, late, lost = [], [0, 0], 0, 0
    for at, (way, kind, case) in enumerate(asks):
        try:
            said, into, out = count.ask(url, key, told(case, way), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", way, kind, case[3], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"way": way, "kind": kind, "words": case[3], "ms": case[4], "said": said, "right": (word == "lamp") == (kind != "scrap")})
        print("ok " if rows[-1]["right"] else "BAD", way.ljust(4), kind.ljust(6), f"{case[4] / 1000:.1f} s", case[3].ljust(36), repr(said[:16]), flush=True)
    print("\n| | scraps, let go | answers, kept | calls, kept |\n|---|---:|---:|---:|")
    for way in ways:
        mine = [[row["right"] for row in rows if (row["way"], row["kind"]) == (way, kind)] for kind, _ in kinds]
        print(f"| {way} | " + " | ".join(f"{sum(one)} of {len(one)}" for one in mine) + " |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
