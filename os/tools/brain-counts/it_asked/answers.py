#!/usr/bin/env python3
"""The lamp asked something by itself: is what they say now an answer to it? A question of its own, `answers.md`, beside the one whom
a line was said to (`for_me_yours.md`).

  answers.py dry      sends nothing: prints two asks
  answers.py [OUT]    160 short calls, one at a time, 80 with ROUNDS=1. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

The talk's own model, which says whom a line was said to, let 16 of 40 replies go to somebody else and took none of 60 other lines
(28 Dec, 16:11). Our Qwen, asked the same, missed 3 of 40 and took 2 of 40. So the talk's model keeps its question, and where the
lamp waits for an answer this one is asked of the stream's model at the same time; a yes makes the line the lamp's.
The fifty lines of `count.py`, and thirty new ones written with this question, before any call.

Bars, over two rounds: replies 68 of 70, lines to somebody else 45 of 50, the late ones 36 of 40. The new lines alone: replies 29 of 30,
the others 27 of 30."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
from count import AWAY, MORNING, ONE, PLANS, TABLE, TWO  # noqa: E402

count.QUESTION = (pathlib.Path(__file__).resolve().parent / "answers.md").read_text().rstrip()
LUNCH = ((44, "voice B", "Are you coming to lunch?"), (39, "voice A", "In five minutes."))
NEW_REPLY = (
    (ONE, (), "You look tired. Bad night?", 5, "voice A", "Baby cry all night.", ()),
    (TWO, LUNCH, "Shall I keep an eye on the soup?", 3, "voice A", "No no, is fine.", ()),
    (ONE + AWAY, (), "Is that a guitar over there?", 8, "voice A", "Bass, actually.", ()),
    (TWO, TABLE, "Do you want to hear what I learned today?", 6, "voice B", "Maybe later.", ()),
    (ONE, (), "What's the best thing you ate this week?", 14, "voice A", "Hmm, my mother's noodles.", ()),
    (ONE, (), "Should I wake you at seven again?", 4, "voice A", "Eight.", ()),
    (TWO + AWAY, (), "Do you two work together?", 7, "voice B", "Since three years.", ()),
    (ONE, (), "Are you nervous about tomorrow?", 11, "voice A", "Don't ask.", ()),
    (ONE + AWAY, (), "Would you rather have it warmer or colder in here?", 5, "voice A", "Colder.", ()),
    (TWO, LUNCH, "How was the film?", 9, "voice A", "I fall asleep.", ()),
    (ONE, (), "Did you find your keys?", 18, "somebody", "Still looking.", ()),
    (ONE, (), "Can I tell you something funny?", 3, "voice A", "Go.", ()),
    (TWO, (), "Is somebody having a birthday?", 6, "voice B", "Him, on Friday.", ()),
    (ONE, (), "Do you play chess?", 16, "voice A", "I used to, with my grandfather.", ()),
    (ONE + AWAY, (), "Shall I remind you to stand up now and then?", 5, "voice A", "Stop asking me that.", ()),
)
NEW_OTHER = (
    (TWO, LUNCH, "Shall I keep an eye on the soup?", 5, "voice B", "Okay, I'll wait downstairs.", ()),
    (TWO, TABLE, "How was the film?", 7, "voice B", "They were quite happy with it.", ()),
    (ONE + AWAY, (), "Did you find your keys?", 6, "voice A", "Hi, yes, I'm calling about the invoice.", ()),
    (TWO, (), "Do you play chess?", 8, "voice A", "Have you got a charger I could borrow?", ()),
    (TWO + AWAY, TABLE, "You look tired. Bad night?", 10, "voice A", "Fine, then we send the old version.", ()),
)
NEW_LATE = (
    (TWO, (), "Can I tell you something funny?", 68, "voice A", "No, that one is mine.", MORNING),
    (TWO, LUNCH, "Is that a guitar over there?", 75, "voice B", "By the window, next to the plant.", MORNING),
    (TWO + AWAY, (), "Are you nervous about tomorrow?", 95, "voice A", "A little, but it will be fine.", MORNING),
    (ONE + AWAY, (), "Should I wake you at seven again?", 110, "voice A", "Half past eight would be better for me.", MORNING),
    (TWO, (), "Would you rather have it warmer or colder in here?", 150, "voice A", "Either is good.", PLANS),
    (TWO, (), "Do you two work together?", 160, "voice B", "Since Monday, no answer.", PLANS),
    (TWO + AWAY, (), "What's the best thing you ate this week?", 185, "voice A", "Ask them about the food too.", PLANS),
    (TWO, TABLE, "Do you want to hear what I learned today?", 200, "voice A", "Yes, please do.", PLANS),
    (TWO, (), "Is somebody having a birthday?", 215, "voice A", "Ten of us, I think.", PLANS),
    (ONE, (), "How was the film?", 240, "somebody", "Traffic is slow on the ring road this evening.", PLANS),
)


def main(argv):
    if argv == ["dry"]:
        print(count.QUESTION, count.told(NEW_REPLY[1], "now"), count.told(NEW_LATE[7], "now"), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    kinds = (("reply", count.REPLY), ("reply, new", NEW_REPLY), ("other", count.OTHER), ("other, new", NEW_OTHER), ("late", count.LATE), ("late, new", NEW_LATE))
    asks = [(kind, case) for _ in range(count.ROUNDS) for kind, cases in kinds for case in cases]
    rows, used, late, lost, took = [], [0, 0], 0, 0, []
    for at, (kind, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said, into, out = count.ask(url, key, count.told(case, "now"), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, case[5], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        took.append(time.monotonic() - began)
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"kind": kind, "words": case[5], "said": said, "right": (word == "yes") == kind.startswith("reply")})
        print("ok " if rows[-1]["right"] else "BAD", kind.ljust(10), case[5].ljust(46), repr(said[:20]), flush=True)
    print("\n| | right |\n|---|---:|")
    for kind, _ in kinds:
        mine = [row["right"] for row in rows if row["kind"] == kind]
        print(f"| {kind} | {sum(mine)} of {len(mine)} |")
    took.sort()
    if took:
        print(f"took {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
