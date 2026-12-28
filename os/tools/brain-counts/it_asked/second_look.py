#!/usr/bin/env python3
"""A line that the lamp took as said to it is read a second time, better, and the judge is asked again. "Hey Lamp, remind me in forty seconds
to feed the cat" came back as "Helen, remind me ...": said to a person, let go, no word and no timer (#13038, 28 Dec, 20:37). The judge isn't
told that it had said yes, nor what the first reader had.

  second_look.py dry      sends nothing: prints one line all three ways
  second_look.py [OUT]    168 short calls, one at a time, 84 with ROUNDS=1. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

Three ways, the question of `for_me_yours.md` to the word in each: `now`, as today; `both`, with what the first reader had and that it was taken
as the lamp's; `name`, the same and that a reader sometimes writes the lamp's name as somebody else's. Every line is made up, the first after
the one that was lost. `lost` are for the lamp and must be kept, `theirs` are for a person or nobody: the second look is there to take them back.

Bars, before any call, over two rounds: `lost` kept at least 8 more of 28 than `now`, `theirs` taken back at most 1 of 28 fewer than `now`. If both ways
hold, the one with fewer words. If `now` keeps 24 of 28 by itself, our Qwen doesn't have the fault, and nothing follows from this."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
from count import AWAY, ONE, TABLE, TWO  # noqa: E402

OLD = ((190, "voice A", "Hey Lamp, what's the weather tomorrow?"), (186, "you", "Dry, and a bit colder than today."))
DESK = ((75, "voice A", "Is Helen in today?"), (71, "voice B", "She's at the printer."))
CALL = ((22, "voice A", "Yes, speaking."), (14, "voice A", "No, that's fine by me."))
# What is in view and how they stand, what was said before, who speaks, the first reading, the better one.
LOST = (
    (ONE, OLD, "voice A", "And then, remind me in forty seconds to feed the cat.", "Helen, remind me in forty seconds to feed the cat."),
    (ONE, (), "voice A", "Hey lad, what time is it?", "Taylor, what time is it?"),
    (ONE + AWAY, (), "somebody", "Hey, lamb, turn the light down a bit.", "Hi, Liam, turn the light down a bit."),
    (TWO, TABLE, "voice A", "Hey let, set a timer for ten minutes.", "Hey Matt, set a timer for ten minutes."),
    (ONE, (), "voice A", "They lamp, tell me a joke.", "Anna, tell me a joke."),
    (ONE, OLD, "voice A", "Hey, land, how do you spell rhythm?", "Helen, how do you spell rhythm?"),
    (TWO, (), "voice B", "Hey, what can you do?", "Hayley, what can you do?"),
    (ONE + AWAY, (), "voice A", "Hey than, wake me up at seven.", "Ethan, wake me up at seven."),
    (ONE, (), "voice A", "Hey Lam, how many grams are in a pound?", "Hey Sam, how many grams are in a pound?"),
    (TWO, TABLE, "voice B", "Hey, land, is it going to rain this afternoon?", "Helen, is it going to rain this afternoon?"),
    (ONE, (), "somebody", "A lamp, make your light blue, please.", "Alan, make your light blue, please."),
    (ONE, OLD, "voice A", "And, stop the timer.", "Ellen, stop the timer."),
    (ONE, (), "voice A", "Hey Lab, look at this drawing. What do you think?", "Hey Bob, look at this drawing. What do you think?"),
    (TWO, (), "voice A", "Hey Len, play something quiet.", "Hey Glenn, play something quiet."),
)
THEIRS = (
    (TWO, DESK, "voice A", "And then, can you print this for me?", "Helen, can you print this for me?"),
    (TWO, TABLE, "voice A", "Let me know what they said.", "Marco, let me know what they said."),
    (TWO + AWAY, (), "voice B", "Hey, can you give me a hand with the desk?", "Hey Tom, can you give me a hand with the desk?"),
    (ONE + AWAY, CALL, "voice A", "Can you send me that again?", "Okay, Julia, can you send me that again?"),
    (TWO, (), "voice A", "What do you think, too bright?", "What do you think, Ana, too tight?"),
    (TWO, TABLE, "voice B", "Tell me the time.", "Tell them it's fine."),
    (ONE + AWAY, CALL, "voice A", "Remind me on Friday.", "I'll remind him on Friday."),
    (TWO, DESK, "voice B", "Hey, are you coming to lunch?", "Helen, are you coming to lunch?"),
    (ONE, (), "somebody", "Turn it down now.", "Turnout is down now, and in other news."),
    (TWO + AWAY, (), "voice A", "Can you turn that off?", "Did Ben turn that off?"),
    (TWO, (), "voice B", "Hey, where did you put the scissors?", "Hey Mia, where did you put the scissors?"),
    (TWO, TABLE, "voice A", "Can you say that?", "Can we say that to them?"),
    (ONE + AWAY, (), "voice A", "Hi, how are you today?", "Hi, Doctor Lang, how are you today?"),
    (TWO, (), "voice A", "Stop, look at me.", "Shop's looking empty."),
)


def told(case, way):
    view, before, who, first, better = case
    lines = "".join(f'- {at} s ago, {by} said: "{line}"\n' for at, by, line in before) or "- nothing\n"
    text = f'{view}Said before, oldest first:\n{lines}Just now, {who} said: "{better}"'
    if way != "now":
        text += f'\nYou have read that sound twice, and this is the better reading. The quicker one had: "{first}" By that you had taken it as said to you.'
    if way == "name":
        text += " Your name, Lamp, is sometimes written down as somebody else's."
    return text


def main(argv):
    if argv == ["dry"]:
        print(*(told(LOST[0], way) for way in ("now", "both", "name")), told(THEIRS[0], "name"), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    kinds, ways = (("lost", LOST), ("theirs", THEIRS)), ("now", "both", "name")
    asks = [(way, kind, case) for _ in range(count.ROUNDS) for kind, cases in kinds for case in cases for way in ways]
    rows, late, lost = [], 0, 0
    for at, (way, kind, case) in enumerate(asks):
        try:
            said, *_ = count.ask(url, key, told(case, way), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", way, kind, case[4], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"way": way, "kind": kind, "words": case[4], "said": said, "right": (word == "lamp") == (kind == "lost")})
        print("ok " if rows[-1]["right"] else "BAD", way.ljust(5), kind.ljust(7), case[4].ljust(56), repr(said[:16]), flush=True)
    print("\n| | for the lamp, kept | for a person, taken back |\n|---|---:|---:|")
    for way in ways:
        mine = [[row["right"] for row in rows if (row["way"], row["kind"]) == (way, kind)] for kind, _ in kinds]
        print(f"| {way} | " + " | ".join(f"{sum(one)} of {len(one)}" for one in mine) + " |")
    print(f"calls {len(rows)}, left out {lost}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
