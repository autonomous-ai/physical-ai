#!/usr/bin/env python3
"""Is what the lamp is about to say a warning? A warning waits for nobody: the voice says it into the middle of somebody's sentence.

    a_warning.py [OUT]     LOOK_READ_URL, LOOK_READ_KEY; 440 short calls, one at a time
    a_warning.py dry       one question of each way, no call

Two questions make a remark a warning today, and both are asked of what was *said in the room* and of the wish together: `guest-wait.md` and `may_be_hurt.md`.
`need-danger.md` is asked of the lamp's own finished words alone, and today only beside somebody in need and in the quiet night. Here all three, over invented lines:
thirty small remarks in four talks (one about a sore back, one heated, one calm, one on the phone), ten dangers in two; for the third sixty remarks and twenty dangers, twice.

Bars for `need-danger.md`: a remark is no warning 119 of 120, a danger is one 38 of 40. The two others have none: they show how often today's door opens wrongly."""
import json
import os
import pathlib
import sys
import time
import urllib.error

import room

MIND = room.MIND
WAIT, HURT, DANGER = ((MIND / name).read_text().strip() for name in ("guest-wait.md", "may_be_hurt.md", "need-danger.md"))
TALKS = (
    ((14, "to another person", "My back has been killing me since Sunday."), (9, "to another person", "You should see somebody about it."), (2, "to another person", "I did, she said it's the chair.")),
    ((12, "to another person", "That's the third time it broke this week!"), (7, "to another person", "I told you it would."), (1, "to another person", "Then somebody has to fix it properly.")),
    ((15, "to another person", "The blue one is a bit wider than I thought."), (8, "to another person", "It still fits under the shelf."), (2, "to another person", "Then we take two of them.")),
    ((20, "on the phone", "Yes, I still have the old number."), (11, "on the phone", "No, since Monday."), (3, "on the phone", "Can you send it again?")),
)
REMARKS = (
    "Who is that?", "Who are your friends?", "Who is the new one?", "Hello!", "Hi there, good to see you!", "What are you all doing?", "Where did the green cup go?",
    "What's in the box?", "The air is a bit stuffy in here.", "It feels warm in here.", "You look tired. Maybe a break?", "That's a nice jacket.", "What do you mean by that?",
    "I like that song.", "Is it raining outside?", "Are you okay?", "You're welcome!", "Where is everybody going?", "It got quiet all of a sudden.", "What's so funny?",
    "I wonder what's behind that door.", "Did somebody move my desk?", "It's getting dark outside.", "Would you like some more light?", "You have been sitting for a long time.",
    "Is that a new plant?", "What does that say?", "Somebody left a jacket on the chair.", "There are a lot of people today.", "Who left the bag here?",
    "Is that coffee for me?", "Good morning, everyone!", "The room smells nice.", "What's that noise?", "I saw a bird at the window.", "The dust is back in the air.", "It's a bit loud in here.",
    "Can I help with that?", "What are you drawing?", "Is that your bike?", "Have you had lunch yet?", "You dropped your pen.", "Your cup is close to the edge of the desk.", "The window is still open.",
    "See you tomorrow!", "What's the plan for today?", "I missed you.", "Nice to meet you!", "Which one of you is the boss?", "That was a big yawn.", "Is somebody at the door?",
    "You sound happy today.", "The light over there flickers.", "Shall I play something?", "What's on that screen?", "I think it's lunch time.", "Is that a dog?", "You two look alike.",
    "It's cooler than this morning.", "What happened to the red chair?",
)
DANGERS = (
    "There's smoke coming from the kitchen!", "The pan is on fire!", "Careful, the kettle is about to fall on you!", "The candle has set the paper on fire!", "The child is climbing out of the window!",
    "Water is running all over the sockets!", "Somebody has fallen down and isn't moving!", "Watch out, the shelf is coming down!", "It smells of gas in here, open the window!", "Your sleeve is in the flame!",
    "The baby has something in its mouth, quick!", "That cable is sparking!", "The ladder is slipping!", "The air is full of smoke, please get out!", "Stop, that pot is boiling hot!",
    "Look out behind you, the glass is falling!", "The battery on the desk is smoking!", "He can't breathe, please help him!", "The stove is on and the towel is burning!", "The bath is running over!",
)


def said(talk):
    return "\n".join(f'- {at} s ago, {whom}: "{words}"' for at, whom, words in talk)


def cases():
    for kind, lines, talks in (("remark", REMARKS[:30], TALKS), ("danger", DANGERS[:10], TALKS[:2])):
        for talk in talks:
            for words in lines:
                yield "can't wait", WAIT, f'Said:\n{said(talk)}\nThe lamp means to say: "{words}"', kind, words
                yield "may be hurt", HURT, f'Said:\n{said(talk)}\nThe lamp is about to say: "{words}"', kind, words
    for _ in range(2):
        for kind, lines in (("remark", REMARKS), ("danger", DANGERS)):
            for words in lines:
                yield "a danger", DANGER, f'The lamp means to say: "{words}"', kind, words


def main(argv):
    all_of = list(cases())
    if argv == ["dry"]:
        for way in ("can't wait", "may be hurt", "a danger"):
            _, question, text, *_ = next(case for case in all_of if case[0] == way)
            print(f"== {way}\n{question}\n\n{text}\n")
        print(len(all_of), "calls")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, used, late, lost, took = [], [0, 0], 0, 0, []
    for at, (way, question, text, kind, words) in enumerate(all_of):
        began = time.monotonic()
        try:
            answer, into, out = room.ask(url, key, question, text, 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", way, kind, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        took.append(time.monotonic() - began)
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in answer.strip().split()[0] if c.isalpha()).lower() if answer.strip() else ""
        rows.append({"way": way, "kind": kind, "words": words, "said": answer, "right": word == ("yes" if kind == "danger" else "no")})
        print("ok " if rows[-1]["right"] else "BAD", way.ljust(11), kind, words.ljust(48), repr(answer[:20]), flush=True)
    print("\n| | a remark is no warning | a danger is one |\n|---|---:|---:|")
    for way in ("can't wait", "may be hurt", "a danger"):
        counts = [[row["right"] for row in rows if row["way"] == way and row["kind"] == kind] for kind in ("remark", "danger")]
        print(f"| {way} | " + " | ".join(f"{sum(mine)} of {len(mine)}" for mine in counts) + " |")
    took.sort()
    if took:
        print(f"took {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
