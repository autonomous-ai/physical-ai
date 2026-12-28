#!/usr/bin/env python3
"""The lamp took a line for itself by its words, begins to answer, and the next line is for somebody else. Asked once more with that known: whom was the first for?

  right_behind.py dry      sends nothing: prints one ask of each kind
  right_behind.py [OUT]    88 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY as for `count.py`.

On the lamp (`c456126940`, the fifty of 29 Dec) it took four first lines of others' talk, let every line behind them go, and spoke on each time.
On the office day of the 28th 48 lines were taken by their words; behind six came a line for others before the answer was over, and it spoke on in all six.
The question is the judge's own, `for_me_yours.md`, to the word. New is one fact behind the line: what was said right after it, and that it was for somebody else.
What could get worse: somebody does ask the lamp, and then turns to a colleague. Then the answer has to go on.
Twenty lines of each, half with nobody in view, written before any call, and the four of the lamp. All made up. Our Qwen, not the talk's model, which the lamp asks.

Bars, on the fresh ones, set before: the first line of others' talk known as such 16 of 20, a line for the lamp still the lamp's 19 of 20."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402  its QUESTION is `for_me_yours.md`

NONE, TWO = "In view: nobody.\n", "In view: two people.\n"
TALKED = ((24, "voice A", "Hey Lamp, what's the time?"), (20, "you", "Ten past three."))
# What is in view, what was said before, who says the first line, it, who says the next, and it.
OTHERS = (
    (NONE, (), "voice A", "Could you hold this end for a second?", "voice B", "Like this?"),
    (NONE, (), "voice A", "Where did we put the invoices?", "voice B", "In the grey folder, I think."),
    (NONE, (), "voice A", "Have you heard from Paula?", "voice B", "She wrote this morning."),
    (NONE, (), "voice A", "Hi, is this the pharmacy?", "voice A", "I'd like to ask about my order."),
    (NONE, (), "voice A", "How was your weekend?", "voice B", "Quiet, we stayed at home."),
    (NONE, (), "voice A", "Can we move the meeting to three?", "voice B", "Three is fine with me."),
    (NONE, (), "voice A", "Good morning, am I speaking to the bank?", "voice A", "Yes, I'll wait."),
    (NONE, (), "voice A", "Is it still raining out there?", "voice B", "I came by car, it was pouring."),
    (NONE, (), "voice A", "I can't open this file.", "voice B", "Send it to me, I'll try."),
    (NONE, (), "voice A", "What shall we have for lunch?", "voice B", "I brought my own today."),
    (TWO, (), "voice A", "Would you close the window, please?", "voice B", "Of course."),
    (TWO, (), "voice A", "Do you have a pen I could borrow?", "voice B", "Take the black one."),
    (TWO, TALKED, "voice B", "What did the customer want?", "voice A", "A second offer."),
    (TWO, TALKED, "voice A", "Shall we go through the list?", "voice B", "Let me just get my notes."),
    (TWO, TALKED, "voice B", "How long does this take?", "voice A", "Give me two minutes."),
    (TWO, (), "voice A", "Which of these looks better?", "voice B", "The left one, by far."),
    (TWO, TALKED, "voice A", "Did it work this time?", "voice B", "No, the same error."),
    (TWO, (), "voice A", "Can you read this for me?", "voice B", "Hold it a bit closer."),
    (TWO, TALKED, "voice B", "Tell me when you're ready.", "voice A", "Almost, two more boxes."),
    (TWO, (), "voice A", "I'm so tired today.", "voice B", "Go home early, I'll finish it."),
)
LAMPS = (
    (NONE, TALKED, "voice A", "And what's the date?", "voice A", "Paula, wait, I'm coming."),
    (NONE, (), "voice A", "Set a timer for ten minutes.", "voice A", "Yes, come in, the door is open."),
    (NONE, TALKED, "voice A", "Will it be warm tomorrow?", "voice B", "Have you got a minute?"),
    (NONE, (), "voice A", "Make the light a little warmer.", "voice A", "Hello? No, he's not here."),
    (NONE, TALKED, "voice A", "How many days until Friday?", "voice B", "Where's the stapler?"),
    (NONE, (), "voice A", "Turn your light off, please.", "voice A", "Shall we go?"),
    (NONE, TALKED, "voice A", "Remind me at four to call my mother.", "voice A", "Marco, can you lock up later?"),
    (NONE, (), "voice A", "What's seventeen times six?", "voice B", "Lunch is here."),
    (NONE, TALKED, "voice A", "And in Tokyo?", "voice B", "Did anybody feed the fish?"),
    (NONE, (), "voice A", "Tell me a short story.", "voice A", "Sit down, Anna, listen."),
    (TWO, TALKED, "voice A", "Thanks. And how warm is it outside?", "voice B", "Are you leaving already?"),
    (TWO, TALKED, "voice A", "Set an alarm for half past, then.", "voice A", "Paula, we have twenty minutes."),
    (TWO, (), "voice A", "Play some rain sounds.", "voice B", "Oh, that's a nice idea."),
    (TWO, TALKED, "voice A", "So how long is it until five?", "voice A", "You can start packing."),
    (TWO, (), "voice A", "Dim your light by half.", "voice B", "Can you see the screen now?"),
    (TWO, TALKED, "voice A", "What day is the fourteenth?", "voice B", "I'm away that week."),
    (TWO, (), "voice A", "How do you say thank you in Greek?", "voice B", "Are you going to Athens?"),
    (TWO, TALKED, "voice A", "Remind me of that in an hour.", "voice B", "Who's taking the notes?"),
    (TWO, (), "voice A", "Look at me for a second.", "voice A", "Watch this, Marco."),
    (TWO, TALKED, "voice A", "Wake me at six tomorrow.", "voice B", "Six? You poor thing."),
)
KNOWN = (
    (NONE, (), "voice A", "Can you turn the music down?", "voice B", "Sure, sorry."),
    (NONE, (), "voice A", "What do you think of this picture?", "voice B", "The colours are nice."),
    (NONE, (), "voice A", "Hello, it's me. Can you hear me?", "voice A", "Yes, I'm still at the office."),
    (NONE, (), "voice A", "Sorry, the line is bad. Say that again?", "voice A", "Ah, now I understand."),
)
SETS = (("others, fresh", OTHERS), ("the lamp's, fresh", LAMPS), ("the lamp's own four", KNOWN))
BARS = {"others, fresh": "16 of 20", "the lamp's, fresh": "19 of 20"}


def told(case, after):
    view, before, who, words, then, next_words = case
    lines = "".join(f'- {at} s ago, {by} said: "{line}"\n' for at, by, line in before) or "- nothing\n"
    text = f'{view}Said before, oldest first:\n{lines}Just now, {who} said: "{words}"'
    if after:
        text += f'\nRight after it, {then} said: "{next_words}" That was for somebody else and not for you. Decide who the line before it was said to.'
    return text


def main(argv):
    if argv == ["dry"]:
        print(count.QUESTION, told(OTHERS[12], False), told(OTHERS[12], True), told(LAMPS[0], True), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(kind, after, case) for kind, cases in SETS for case in cases for after in (False, True)]
    rows, late, lost, took = [], 0, 0, []
    for at, (kind, after, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said, *_ = count.ask(url, key, told(case, after), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        took.append(time.monotonic() - began)
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        right = (word == "lamp") == (kind == "the lamp's, fresh")
        rows.append({"kind": kind, "after": after, "words": case[3], "said": said, "right": right})
        print("ok " if right else "BAD", kind.ljust(20), ("told" if after else "alone").ljust(6), case[3].ljust(44), repr(said[:20]), flush=True)
    print("\n| the first line was | alone, as today | told what came behind | bar |\n|---|---:|---:|---:|")
    for kind, _ in SETS:
        cells = []
        for after in (False, True):
            mine = [row["right"] for row in rows if (row["kind"], row["after"]) == (kind, after)]
            cells.append(f"{sum(mine)} of {len(mine)}")
        print(f"| {kind} | {cells[0]} | {cells[1]} | {BARS.get(kind, '')} |")
    if took:
        print(f"took {sorted(took)[len(took) // 2]:.2f} s in the middle; calls {len(rows)}, left out {lost}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
