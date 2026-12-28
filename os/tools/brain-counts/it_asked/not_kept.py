#!/usr/bin/env python3
"""The lamp took a line by its words alone, answered, and the next line is for somebody else. Before that exchange is kept in memory: whom was the first line for?

  not_kept.py dry      sends nothing: prints one ask of each kind
  not_kept.py [OUT]    40 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY as for `count.py`.

On the lamp (`c456126940`, the fifty of 29 Dec) all four wrongly taken lines were kept, 2 to 8 s after the answer ended (`Mind::journal`). Row 6 wants none.
On the office day of the 28th 48 lines were taken by their words, 41 were kept, and behind 13 came a line for a person or a phone within 25 s: only those would be asked.
The ask is `right_behind.py`'s, told what came behind, to the word. There it found 20 of 20 of others' lines and left the lamp 16 of 20 of its own: too few to break an answer off.
Here a mistake costs something else: the answer is said in full, and one exchange isn't written down. What somebody asks it to remember is kept by a call of its own and isn't touched.
Forty fresh lines, written before any call, all made up. Our Qwen.

Bars, set before: others' exchanges not kept 18 of 20, the lamp's own kept 15 of 20."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
import right_behind  # noqa: E402

NONE, TWO, TALKED = right_behind.NONE, right_behind.TWO, right_behind.TALKED
OTHERS = (
    (NONE, (), "voice A", "Did you bring the charger?", "voice B", "It's in my bag."),
    (NONE, (), "voice A", "Can you open the other window too?", "voice B", "It's stuck, I tried."),
    (NONE, TALKED, "voice B", "What was her name again?", "voice A", "Helena, from the front desk."),
    (NONE, (), "voice A", "Hello, is anybody there?", "voice A", "Yes, it's about the parcel."),
    (NONE, (), "voice A", "How many people are coming on Sunday?", "voice B", "Eight, if Karl can make it."),
    (NONE, TALKED, "voice A", "Can you hold the ladder?", "voice B", "Got it, go up."),
    (NONE, (), "voice A", "I think we should paint it green.", "voice B", "Green? My mother would hate it."),
    (NONE, (), "voice A", "Sorry, you're breaking up.", "voice A", "Now it's better. What did he say?"),
    (NONE, TALKED, "voice B", "Is there any coffee left?", "voice A", "Half a pot."),
    (NONE, (), "voice A", "Did they pay the invoice?", "voice B", "Not yet, I'll call them."),
    (TWO, (), "voice A", "What do you think, shall we take it?", "voice B", "It's too expensive."),
    (TWO, TALKED, "voice A", "Could you scroll down a bit?", "voice B", "Here, or further?"),
    (TWO, (), "voice A", "Why is it so cold in here?", "voice B", "Somebody left the door open."),
    (TWO, TALKED, "voice B", "Where shall I put this box?", "voice A", "Under the table, please."),
    (TWO, (), "voice A", "Do you remember the hotel in Porto?", "voice B", "With the terrible breakfast!"),
    (TWO, TALKED, "voice A", "Can you say that once more?", "voice B", "I said I'm leaving at five."),
    (TWO, (), "voice A", "Have you got change for a twenty?", "voice B", "Let me look."),
    (TWO, (), "voice A", "My back hurts again.", "voice B", "You should see somebody about that."),
    (TWO, TALKED, "voice B", "Is that your phone?", "voice A", "No, mine is silent."),
    (TWO, (), "voice A", "Tell me how it went.", "voice B", "Better than I thought, they were nice."),
)
LAMPS = (
    (NONE, TALKED, "voice A", "And when does the sun set?", "voice B", "We should get going soon."),
    (NONE, (), "voice A", "Set an alarm for seven.", "voice B", "Don't you have the day off?"),
    (NONE, (), "voice A", "What's a good name for a cat?", "voice B", "You're not getting a cat."),
    (NONE, TALKED, "voice A", "Turn your light to orange.", "voice A", "Hanna, look at this."),
    (NONE, (), "voice A", "How do you spell necessary?", "voice B", "I never know that either."),
    (NONE, (), "voice A", "I had such a long day.", "voice A", "Yes, hello? No, she's out."),
    (NONE, TALKED, "voice A", "What's the news today?", "voice B", "Oh please, not during dinner."),
    (NONE, (), "voice A", "Tell me something about whales.", "voice B", "Did you feed the dog?"),
    (NONE, (), "voice A", "How many grams are in a pound?", "voice B", "The scale is in the drawer."),
    (NONE, TALKED, "voice A", "Stop the timer.", "voice B", "Is it ready?"),
    (TWO, TALKED, "voice A", "What's the weather in Lisbon?", "voice B", "I want to go there so badly."),
    (TWO, (), "voice A", "Play some birds.", "voice B", "That's sweet."),
    (TWO, TALKED, "voice A", "Remind me at nine to call the bank.", "voice B", "They only open at ten."),
    (TWO, (), "voice A", "Who wrote The Magic Mountain?", "voice B", "I know that one!"),
    (TWO, TALKED, "voice A", "Make it a little darker.", "voice B", "I can hardly see my book."),
    (TWO, (), "voice A", "What can you do?", "voice B", "Ask it to dance."),
    (TWO, TALKED, "voice A", "Set a timer for the eggs, six minutes.", "voice B", "I like mine soft."),
    (TWO, (), "voice A", "How old is the universe?", "voice A", "Kids, you have to hear this."),
    (TWO, TALKED, "voice A", "And in dollars?", "voice B", "That's cheaper than here."),
    (TWO, (), "voice A", "Look to the left.", "voice B", "Ha, it does it!"),
)
SETS = (("others' exchange", OTHERS, "18 of 20"), ("the lamp's own", LAMPS, "15 of 20"))


def main(argv):
    if argv == ["dry"]:
        print(count.QUESTION, right_behind.told(OTHERS[2], True), right_behind.told(LAMPS[0], True), sep="\n\n")
        print([(kind, len(cases)) for kind, cases, _ in SETS])
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(kind, case) for kind, cases, _ in SETS for case in cases]
    rows, late, lost, took = [], 0, 0, []
    for at, (kind, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said, *_ = count.ask(url, key, right_behind.told(case, True), 20 if at else 60)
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
        # Kept unless a word says that it was somebody else's: no answer keeps it, as today.
        kept = word not in ("person", "phone", "radio", "pet", "self")
        right = kept == (kind == "the lamp's own")
        rows.append({"kind": kind, "words": case[3], "said": said, "right": right})
        print("ok " if right else "BAD", kind.ljust(18), case[3].ljust(44), case[5].ljust(38), repr(said[:14]), flush=True)
    print("\n| exchange | right | bar |\n|---|---:|---:|")
    for kind, cases, bar in SETS:
        mine = [row["right"] for row in rows if row["kind"] == kind]
        print(f"| {kind} {'kept' if kind.startswith('the') else 'not kept'} | {sum(mine)} of {len(mine)} | {bar} |")
    if took:
        print(f"took {sorted(took)[len(took) // 2]:.2f} s in the middle; calls {len(rows)}, left out {lost}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
