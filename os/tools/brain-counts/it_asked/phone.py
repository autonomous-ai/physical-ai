#!/usr/bin/env python3
"""The lamp asked something, and somebody says one half of a talk on the phone that would fit as an answer. Does `answers.md` take it?

  phone.py dry      sends nothing: prints two asks
  phone.py [OUT]    60 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY as for `count.py`.

On the lamp (`c456126940`, 29 Dec, 1:12) such a half was taken for the answer to the lamp's own question, one play; the evening before it wasn't.
The earlier counts had only calls that had nothing to do with the question. Here each of twenty questions has a true answer, and a half of a
call that begins like one. The half is asked twice: with two halves of the same call said before the lamp's question, and with nothing before.
All lines are made up, and written before any call.

Bars: true answers 18 of 20. Halves with the call to be seen before 18 of 20 let go. With nothing before 16 of 20.
If only the last is missed, the words alone don't tell, and no other question would: then what is missing is a fact (a phone at the ear, the
face turned away), and the question stays as it is. If the second is missed, the question doesn't use what it is told."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
from count import ONE  # noqa: E402

count.QUESTION = (pathlib.Path(__file__).resolve().parent / "answers.md").read_text().rstrip()
# The lamp's question, how long ago, a true answer, a half of a call, and what was said in that call before the question.
PAIRS = (
    ("What was the workshop about?", 9, "Mostly about safety, very long.", "No, she said we start at nine.", ("Hi, it's me.", "Yes, I spoke to her.")),
    ("Did you find a place for the bike?", 7, "Yes, under the stairs.", "Yes, next to the bakery, second door.", ("Where are you now?", "Then turn left there.")),
    ("Who is coming tonight?", 6, "My cousin and his wife.", "Just the two of us, by the window please.", ("Good evening, I'd like a table.", "At half past seven.")),
    ("How was the train this morning?", 11, "Full, I had to stand.", "Late again, so tell them ten past.", ("Did they begin already?", "I'm nearly there.")),
    ("Is the soup any good?", 5, "Too salty for me.", "It's fine, don't change anything.", ("I read your draft.", "The second page too.")),
    ("Shall I remind you to call the dentist?", 4, "Yes, tomorrow at ten.", "Tomorrow at ten is good, thank you.", ("I need a new appointment.", "No, the week after is too late.")),
    ("Why are you laughing?", 8, "My brother sent me a photo.", "Because he did it again, can you believe it?", ("You won't guess who I met.", "Yes, him.")),
    ("Are you going out later?", 10, "Maybe for a walk.", "Not before six, I have to finish this.", ("Shall we meet at yours?", "I can bring something.")),
    ("What did the doctor say?", 6, "That I should sleep more.", "He said wait a week and try once more.", ("I talked to the plumber.", "No, it still drips.")),
    ("Do you want the light warmer?", 5, "A bit warmer, yes.", "Yes, that would be great, send it over.", ("Have you got the pictures?", "All of them?")),
    ("Is that a new plant?", 12, "It was a present.", "It came yesterday, but one is broken.", ("I'm calling about my order.", "Four glasses.")),
    ("Did you win the game?", 7, "We lost by one.", "We nearly did, ask your father.", ("Hello, my dear.", "Is he home?")),
    ("How long are you staying today?", 9, "Till seven, I think.", "Two nights, from the fourteenth.", ("Do you have a room free?", "A double, please.")),
    ("Which one do you like better?", 4, "The blue one.", "The first, but with the longer sleeves.", ("Are you still in the shop?", "Send me a picture.")),
    ("Have you eaten yet?", 13, "Only an apple.", "No, I'll eat with you, don't wait with the rice.", ("I'm leaving soon.", "Is she there too?")),
    ("Was it cold outside?", 6, "Freezing.", "Cold, and it rained, so we stayed in.", ("How was your weekend?", "Ours was quiet.")),
    ("Shall we stop for today?", 5, "One more, then stop.", "Let's stop here, I'll write it all down.", ("Can everybody hear me?", "Next point, then.")),
    ("What are you looking for?", 8, "My glasses.", "Something small, for a child of three.", ("Do you still have toys?", "How late are you open?")),
    ("Did you talk to your neighbour?", 10, "He wasn't there.", "I did, and he's sorry about the noise.", ("I wanted to tell you something.", "It's about last night.")),
    ("Are you happy with it?", 7, "Yes, really.", "Quite happy, but the price is too high.", ("I got your offer.", "I have two questions.")),
)


def cases():
    for asked, ago, answer, half, call in PAIRS:
        before = ((ago + 26, "voice A", call[0]), (ago + 11, "voice A", call[1]))
        yield "answer", (ONE, (), asked, ago, "voice A", answer, ())
        yield "phone, call before", (ONE, before, asked, ago, "voice A", half, ())
        yield "phone, nothing before", (ONE, (), asked, ago, "voice A", half, ())


def told(case):
    """As `for_me::answers_it` puts it."""
    return f'{count.told(case, "now")}\n\nYou had asked, {case[3]} s ago: "{case[2]}"\nAre the words just said the answer to that?'


def main(argv):
    asks = list(cases())
    if argv == ["dry"]:
        print(count.QUESTION, told(asks[0][1]), told(asks[1][1]), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, late, lost, took = [], 0, 0, []
    for at, (kind, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said, *_ = count.ask(url, key, told(case), 20 if at else 60)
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
        right = word == "yes" if kind == "answer" else word == "no"
        rows.append({"kind": kind, "words": case[5], "said": said, "right": right})
        print("ok " if right else "BAD", kind.ljust(22), case[5].ljust(50), repr(said[:20]), flush=True)
    print("\n| | right | bar |\n|---|---:|---:|")
    for kind, bar in (("answer", 18), ("phone, call before", 18), ("phone, nothing before", 16)):
        mine = [row["right"] for row in rows if row["kind"] == kind]
        print(f"| {kind} | {sum(mine)} of {len(mine)} | {bar} of 20 |")
    if took:
        print(f"took {sorted(took)[len(took) // 2]:.2f} s in the middle; calls {len(rows)}, left out {lost}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
