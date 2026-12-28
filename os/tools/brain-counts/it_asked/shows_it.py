#!/usr/bin/env python3
"""The lamp took a line for itself and has begun to answer; the next line is for somebody else. Does that next line show that the first wasn't for the lamp either?

  shows_it.py dry      sends nothing: prints one ask of each kind
  shows_it.py [OUT]    84 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY as for `count.py`.

`right_behind.py` asked whom the first line was for once more, told what came behind: 20 of 20 of others' lines known, but the lamp's own fell from 19 to 16 of 20.
The three were a remark or a turn to somebody that also fits as a reply. So here the question is about the next line alone, and only what does or answers what the first one asked counts.
Twenty fresh lines of each kind, written before any call; most of the lamp's are the hard kind, a remark on what was asked. The 44 of `right_behind.py` run beside them and count for no bar.
All made up. Our Qwen. It is the last try by words: missed, nothing is built.

Bars, on the fresh ones, set before: others' first lines found out 16 of 20, a line for the lamp left alone 19 of 20."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
import right_behind  # noqa: E402

QUESTION = """Somebody said a line in a room with a small lamp that can talk. The lamp took it for itself and has begun to answer. Then the next line was said, and that one was not for the lamp. Decide whether the next line shows that the first one was not for the lamp either.
It shows that when somebody gives the answer the first line asked for, does or agrees to do what it asked, or when the same voice goes on as if somebody the room can't hear had replied: then they are on the phone.
It doesn't show that when it is a remark on what the lamp was asked, a new matter, or somebody being called or spoken to about something else: people often ask the lamp something and then talk to each other.
Answer with one word: yes or no."""
# Who says the first line, it, who says the next, and it.
OTHERS = (
    ("voice A", "Can you pass me the tape?", "voice B", "Here you go."),
    ("voice A", "What time does your train leave?", "voice B", "At ten to six."),
    ("voice A", "Did you lock the door downstairs?", "voice B", "Yes, twice."),
    ("voice A", "Hello, can you hear me now?", "voice A", "Good. So, about Thursday."),
    ("voice A", "How do you like the new chairs?", "voice B", "They're a bit hard, to be honest."),
    ("voice A", "Could you turn that down a little?", "voice B", "Oh, sorry, is that better?"),
    ("voice A", "What's the password for the printer?", "voice B", "It's on the note under it."),
    ("voice A", "Who was that at the door?", "voice B", "Just the post."),
    ("voice A", "Sorry, could you repeat the last part?", "voice A", "Ah, the fourth. Yes, that works."),
    ("voice A", "Are you coming with us tonight?", "voice B", "I can't, I have my course."),
    ("voice A", "Do you know where Marta is?", "voice B", "In the kitchen, I think."),
    ("voice A", "Can you help me carry this?", "voice B", "Sure, wait, I'll take that side."),
    ("voice A", "What did the doctor say?", "voice B", "That it's nothing serious."),
    ("voice A", "Is this seat free?", "voice B", "Yes, please, sit down."),
    ("voice A", "How much did you pay for it?", "voice B", "Forty, with the cable."),
    ("voice A", "Hi, how are you doing?", "voice A", "Oh no, since when?"),
    ("voice A", "Can you send me the photos?", "voice B", "I'll do it right now."),
    ("voice A", "What do you want to drink?", "voice B", "Just water, thanks."),
    ("voice A", "When is the rent due?", "voice B", "On the first, as always."),
    ("voice A", "Could you check my spelling here?", "voice B", "Give it to me. There, two l's."),
)
LAMPS = (
    ("voice A", "Play the sound of the sea.", "voice B", "Oh, I love that one."),
    ("voice A", "What day is the third of May?", "voice B", "Isn't that your birthday?"),
    ("voice A", "Look over here, please.", "voice A", "See, Paul, it really follows."),
    ("voice A", "Will it rain this afternoon?", "voice B", "I hope not, I came by bike."),
    ("voice A", "Set a timer for five minutes.", "voice B", "Are you making tea?"),
    ("voice A", "How far is it to the moon?", "voice B", "Why do you want to know that?"),
    ("voice A", "Tell us a joke.", "voice B", "Not again, please."),
    ("voice A", "Make your light blue.", "voice B", "That looks nice."),
    ("voice A", "How do you say good night in Italian?", "voice A", "Marta, you should learn it too."),
    ("voice A", "Wake me at half past six.", "voice B", "So early?"),
    ("voice A", "What's fifteen percent of eighty?", "voice B", "You could do that in your head."),
    ("voice A", "Remind me to water the plants tonight.", "voice B", "The big one looks thirsty already."),
    ("voice A", "How warm is it outside?", "voice B", "Do you want to go for a walk?"),
    ("voice A", "Turn your light down a bit.", "voice A", "Come in, we're just sitting here."),
    ("voice A", "What's the capital of Peru?", "voice B", "We were there last year."),
    ("voice A", "Nod for me.", "voice B", "Ha, did you see that?"),
    ("voice A", "How long until eight o'clock?", "voice A", "Kids, shoes on."),
    ("voice A", "Do you know a good soup for tonight?", "voice B", "I'm not very hungry."),
    ("voice A", "Is tomorrow a holiday?", "voice B", "My office is open."),
    ("voice A", "Can you sing something?", "voice B", "Wait, I'll film it."),
)
def before(cases):
    return tuple(case[2:] for case in cases)


SETS = (("others, fresh", OTHERS, "yes"), ("the lamp's, fresh", LAMPS, "no"), ("others, seen before", before(right_behind.OTHERS), "yes"),
        ("the lamp's, seen before", before(right_behind.LAMPS), "no"), ("the lamp's own four", before(right_behind.KNOWN), "yes"))
BARS = {"others, fresh": "16 of 20", "the lamp's, fresh": "19 of 20"}


def told(case):
    who, words, then, next_words = case
    return f'First, {who} said: "{words}"\nThen {then} said: "{next_words}"'


def main(argv):
    if argv == ["dry"]:
        print(QUESTION, told(OTHERS[0]), told(LAMPS[0]), sep="\n\n")
        print([(kind, len(cases)) for kind, cases, _ in SETS])
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    count.QUESTION = QUESTION
    asks = [(kind, case, wanted) for kind, cases, wanted in SETS for case in cases]
    rows, late, lost, took = [], 0, 0, []
    for at, (kind, case, wanted) in enumerate(asks):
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
        rows.append({"kind": kind, "words": case[1], "said": said, "right": word == wanted})
        print("ok " if word == wanted else "BAD", kind.ljust(24), case[1].ljust(44), case[3].ljust(36), repr(said[:12]), flush=True)
    print("\n| the first line was | right | bar |\n|---|---:|---:|")
    for kind, cases, _ in SETS:
        mine = [row["right"] for row in rows if row["kind"] == kind]
        print(f"| {kind} | {sum(mine)} of {len(mine)} | {BARS.get(kind, '')} |")
    if took:
        print(f"took {sorted(took)[len(took) // 2]:.2f} s in the middle; calls {len(rows)}, left out {lost}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
