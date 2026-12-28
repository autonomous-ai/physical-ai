#!/usr/bin/env python3
"""As `phone.py`, and the question is told whom the lines before were said to, as the lamp itself had judged them.

  phone_told.py dry      sends nothing: prints one ask of each kind
  phone_told.py [OUT]    200 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY as for `count.py`.

`phone.py`, 29 Dec, 1:24: true answers 20 of 20, halves of a call let go 3 of 20 with the call before the question, 1 of 20 without. The
judge's word on every earlier line is in `world/state` (`happened`, `said_to`), and `for_me::told` leaves it out: the question reads the
words of a call and isn't told that it was one. Here a line's mark stands in it: `voice A said, on the phone: "..."`, or, as the judge
often takes a call for a talk with somebody else, `voice A said, to somebody else: "..."`. The question itself is unchanged.

What could get worse is a true answer right after a call, so that is asked too, told and untold.
Twenty fresh pairs, written before any call, beside the twenty known ones. All made up.

Bars, on the fresh ones, set before: a half let go, marked as a call, 18 of 20; marked as to somebody else, 16 of 20; a true answer behind
the marked call still taken, 18 of 20. One missed, and it isn't built."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
import phone  # noqa: E402  sets count.QUESTION
from count import ONE  # noqa: E402

FRESH = (
    ("Did the parcel arrive?", 8, "It's in the kitchen.", "It arrived, but the box was open.", ("Good morning, I have a complaint.", "The number is on the paper.")),
    ("What are you cooking tonight?", 6, "Rice with egg.", "Fish, so bring something white to drink.", ("What time do you come?", "No, just yourselves.")),
    ("Did you sleep on the plane?", 10, "Two hours, maybe.", "Not at all, I'll go straight to the hotel.", ("We've just landed.", "It took ages.")),
    ("Is your sister better?", 5, "Much better, thanks.", "She's better, she'll be in on Monday.", ("I'm calling for my sister.", "In your class, yes.")),
    ("Which song was that?", 7, "An old one from my school days.", "The third one, play it a little slower.", ("I listened to all of them.", "You sing very well.")),
    ("Shall I wake you before the call?", 4, "Five minutes before, please.", "Half an hour before, at the main gate.", ("Where do we meet?", "And when should I be there?")),
    ("How far did you run?", 9, "Six kilometres.", "Only to the bridge, then my knee hurt again.", ("Doctor, it's about my knee.", "Since last week.")),
    ("Do you like your new chair?", 12, "It's a bit hard.", "I like it, but it has to go back, a wheel is missing.", ("I bought a chair from you.", "On Saturday.")),
    ("What is the baby's name?", 6, "They haven't chosen yet.", "Same as grandfather's, isn't that lovely?", ("Have you heard the news?", "This morning, at five.")),
    ("Are you nearly finished?", 5, "One more page.", "Nearly, give me until four.", ("I know, I know, I'm late.", "The numbers are in already.")),
    ("Did you water the garden?", 11, "It rained.", "Every evening, just as you showed me.", ("How is the holiday?", "Everything is fine here.")),
    ("Why is the window open?", 7, "It smells of paint.", "Because it doesn't close any more, that's why I'm calling.", ("Is that the landlord?", "Second floor, on the left.")),
    ("Would you like some music?", 4, "Something slow.", "Yes, a small band, and not too loud.", ("We're planning the party.", "About sixty people.")),
    ("Who won?", 8, "The other team.", "She did, by one point, you should have seen it!", ("Guess where I am.", "The whole school was there.")),
    ("Have you decided about the trip?", 9, "I'm still thinking.", "We'll take the earlier one, two adults.", ("I'd like to book a flight.", "To the coast.")),
    ("Is the printer working again?", 6, "It is now.", "No, it still says the same, I've tried that.", ("I spoke to your colleague before.", "It's the big grey one.")),
    ("What's in the bag?", 5, "Oranges.", "My laptop and the keys, I left it on the bus.", ("Is this the lost property office?", "Line twelve.")),
    ("Was the film sad?", 10, "The end was.", "Very, you'd have cried, let's watch it when you're here.", ("I miss you too.", "We went out last night.")),
    ("Do you need a break?", 4, "In ten minutes.", "Yes, everybody back at three, please.", ("Any questions so far?", "Then I'll share the next page.")),
    ("Where did you leave your umbrella?", 7, "At work.", "Behind the door, can you bring it down?", ("Are you still upstairs?", "It has begun to rain.")),
)
SETS = (("known", phone.PAIRS), ("fresh", FRESH))
MARKS = {"untold": "", "phone": ", on the phone", "other": ", to somebody else"}
KINDS = (("half", "untold"), ("half", "phone"), ("half", "other"), ("answer", "untold"), ("answer", "phone"))
BARS = {("half", "phone"): 18, ("half", "other"): 16, ("answer", "phone"): 18}


def told(asked, ago, words, call, mark):
    case = (ONE, ((ago + 26, "voice A", call[0]), (ago + 11, "voice A", call[1])), asked, ago, "voice A", words, ())
    text = phone.told(case)
    for line in call:
        text = text.replace(f'voice A said: "{line}"', f'voice A said{MARKS[mark]}: "{line}"')
    return text


def asks():
    for name, pairs in SETS:
        for asked, ago, answer, half, call in pairs:
            for what, mark in KINDS:
                yield name, what, mark, half if what == "half" else answer, told(asked, ago, half if what == "half" else answer, call, mark)


def main(argv):
    todo = list(asks())
    if argv == ["dry"]:
        print(count.QUESTION, *(one[4] for one in todo[:5]), f"{len(todo)} calls", sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, late, lost, took = [], 0, 0, []
    for at, (name, what, mark, words, text) in enumerate(todo):
        began = time.monotonic()
        try:
            said, *_ = count.ask(url, key, text, 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", name, what, mark, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        took.append(time.monotonic() - began)
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        right = word == ("yes" if what == "answer" else "no")
        rows.append({"set": name, "what": what, "mark": mark, "words": words, "said": said, "right": right})
        if not right:
            print("BAD", name, what.ljust(6), mark.ljust(6), words.ljust(56), repr(said[:20]), flush=True)
    print("\n| | the lines before | known | fresh | bar, fresh |\n|---|---|---:|---:|---:|")
    for what, mark in KINDS:
        cells = []
        for name, _ in SETS:
            mine = [row["right"] for row in rows if (row["set"], row["what"], row["mark"]) == (name, what, mark)]
            cells.append(f"{sum(mine)} of {len(mine)}")
        print(f"| {what} | {mark} | {cells[0]} | {cells[1]} | {BARS.get((what, mark), '')} |")
    if took:
        print(f"took {sorted(took)[len(took) // 2]:.2f} s in the middle; calls {len(rows)}, left out {lost}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
