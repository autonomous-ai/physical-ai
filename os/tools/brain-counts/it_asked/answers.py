#!/usr/bin/env python3
"""The lamp asked something by itself: is what they say now an answer to it? A question of its own, `answers.md`, beside the one whom
a line was said to (`for_me_yours.md`).

  answers.py dry      sends nothing: prints two asks
  answers.py [OUT]    210 short calls, one at a time, 105 with ROUNDS=1. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

The talk's own model, which says whom a line was said to, let 16 of 40 replies go to somebody else and took none of 60 other lines
(28 Dec, 16:11). Our Qwen, asked the same, missed 3 of 40 and took 2 of 40. So the talk's model keeps its question, and where the
lamp waits for an answer this one is asked of the stream's model at the same time; a yes makes the line the lamp's.
The fifty lines of `count.py`, and thirty new ones written with this question, before any call.

The first count, 28 Dec at 16:31, with the lamp's question only in the list: replies 64 of 70, lines to somebody else 47 of 50, late
ones 34 of 40: three of four bars missed. Now it stands behind the list by itself, with how long ago it was and how much was said since,
and twenty-five more lines were written before the second count.

Bars, over two rounds: replies 87 of 90, lines to somebody else 54 of 60, the late ones 54 of 60. The fresh ones alone: replies 19 of
20, the others 27 of 30."""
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


# Written after the first count, before the second.
SHOP = ((150, "voice A", "Is the shop still open?"), (143, "voice B", "Until eight."), (70, "voice A", "Then let's go at seven."), (12, "voice B", "Do we need bread?"))
FRESH_REPLY = (
    (ONE, (), "Are you hungry? You skipped lunch.", 6, "voice A", "I eat already.", ()),
    (TWO, TABLE, "Shall I dim the light for the film?", 4, "voice A", "Leave it.", ()),
    (ONE + AWAY, (), "Where did you grow up?", 9, "voice A", "Small town, near the sea.", ()),
    (ONE, (), "Do you want the window tip I read about?", 5, "voice A", "Sure, why not.", ()),
    (TWO, LUNCH, "Who made that cake?", 7, "voice B", "She did.", ()),
    (ONE, (), "How is your back today?", 13, "voice A", "Better better.", ()),
    (TWO + AWAY, (), "Are you two going out tonight?", 5, "voice A", "Too tired.", ()),
    (ONE, (), "What are you reading?", 16, "somebody", "Is a book about bees.", ()),
    (ONE + AWAY, (), "Want me to count down with you?", 3, "voice A", "I can do it alone.", ()),
    (TWO, (), "Is it your first day here?", 10, "voice B", "Second.", ()),
)
FRESH_OTHER = (
    (TWO, LUNCH, "How is your back today?", 5, "voice B", "I'll bring you a sandwich then.", ()),
    (TWO, TABLE, "What are you reading?", 6, "voice B", "That we're too expensive.", ()),
    (ONE + AWAY, (), "Are you hungry? You skipped lunch.", 8, "voice A", "Good afternoon, I'd like to change my booking.", ()),
    (TWO, (), "Where did you grow up?", 7, "voice A", "Could you close the door behind you?", ()),
    (ONE, (), "Shall I dim the light for the film?", 9, "somebody", "Stay with us, we're back after the break.", ()),
)
FRESH_LATE = (
    (TWO, (), "Are you hungry? You skipped lunch.", 160, "voice A", "Yes, and milk.", SHOP),
    (TWO + AWAY, (), "Shall I dim the light for the film?", 170, "voice A", "I think there's some left.", SHOP),
    (TWO, (), "Where did you grow up?", 180, "voice A", "Two, if they have the dark one.", SHOP),
    (TWO, (), "How is your back today?", 200, "voice A", "No, we have enough.", SHOP),
    (TWO, (), "Are you two going out tonight?", 155, "voice A", "Only for the weekend.", SHOP),
    (TWO, TABLE, "Who made that cake?", 65, "voice B", "Leave it by the stairs.", MORNING),
    (TWO + AWAY, (), "Want me to count down with you?", 80, "voice B", "It isn't heavy.", MORNING),
    (TWO, (), "Is it your first day here?", 145, "voice A", "Thursday week, then.", PLANS),
    (TWO, (), "What are you reading?", 190, "voice A", "Thanks, and copy me in.", PLANS),
    (ONE, (), "Do you want the window tip I read about?", 210, "somebody", "Tonight at eight, a film for the whole family.", PLANS),
)


def told(case):
    """As the judge is told, and behind it what the lamp had asked."""
    _, before, asked, ago, *_ = case
    since = sum(at < ago for at, *_ in (*before, *case[6]))
    others = f", and {since} line{'s' if since > 1 else ''} said since {'were' if since > 1 else 'was'} for others." if since else ""
    return f'{count.told(case, "now")}\n\nYou had asked, {ago} s ago: "{asked}"{others}\nAre the words just said the answer to that?'


def main(argv):
    if argv == ["dry"]:
        print(count.QUESTION, told(NEW_REPLY[1]), told(NEW_LATE[7]), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    kinds = (("reply", count.REPLY), ("reply, new", NEW_REPLY), ("other", count.OTHER), ("other, new", NEW_OTHER), ("late", count.LATE), ("late, new", NEW_LATE), ("reply, fresh", FRESH_REPLY), ("other, fresh", FRESH_OTHER), ("late, fresh", FRESH_LATE))
    asks = [(kind, case) for _ in range(count.ROUNDS) for kind, cases in kinds for case in cases]
    rows, used, late, lost, took = [], [0, 0], 0, 0, []
    for at, (kind, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said, into, out = count.ask(url, key, told(case), 20 if at else 60)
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
        print("ok " if rows[-1]["right"] else "BAD", kind.ljust(12), case[5].ljust(46), repr(said[:20]), flush=True)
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
