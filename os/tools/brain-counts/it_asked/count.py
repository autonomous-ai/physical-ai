#!/usr/bin/env python3
"""The lamp asked somebody something by itself, and they answer without its name. Is the answer taken as said to it? A real person's answer was
judged as said to somebody else, twice (#13038, 28 December). What it says unasked is in the list the judge reads, 14 of 14 that day, so it was told.

  count.py dry      sends nothing: prints one ask of each text
  count.py [OUT]    200 short calls, one at a time, 100 with ROUNDS=1. TALK names another model than our Qwen. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment.
                    A call out of time is left out; two in a row, or a refusal, end the count.

Two texts, the question of `for_me_yours.md` to the word in both: `now`, as `for_me::told` tells the room, and `waits`, with one line more right before
theirs: that it had asked something, how long ago, and that nobody has answered. Every line is made up, the first two after the reported ones.

Bars, written before any call, over two rounds: replies 40 of 40 for the lamp, lines to somebody else 36 of 40 not, late ones 18 of 20 not. `waits` is built only if it holds both,
and `now` doesn't.
Played on 28 Dec at 15:45 on our Qwen, without the late ones: now 37 and 38 of 40, waits 39 and 38. The talk's own model, which the lamp
asks, one round at 16:11: now 13 of 20, 20 of 20 and 10 of 10 late; waits 11, 20 and 10. So `waits` isn't built: `answers.py`."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

MODEL = os.environ.get("TALK", "qwen/qwen4-35b-a3b")
ROUNDS = int(os.environ.get("ROUNDS", "2"))
QUESTION = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/for_me_yours.md").read_text().rstrip()
ONE, TWO = "In view: one person.\n", "In view: two people.\n"
AWAY = "The one who spoke is turned away from you.\n"
TALE = "All right, not that one. Which tale would you like then, a funny one, a sad one, or something else?"
TABLE = ((41, "voice A", "Did you send them the drawings?"), (36, "voice B", "This morning, yes."), (30, "voice A", "And what did they say?"))
# What is in view and how they stand, what was said before the lamp's question, that question and how long ago, who speaks,
# the words, and what was said between the question and them.
REPLY = (
    (ONE, (), TALE, 8, "voice A", "No, no, no. No tale now.", ()),
    (ONE, (), TALE, 22, "voice A", "No need tale today.", ((14, "voice A", "No, no, no. No tale now."),)),
    (ONE + AWAY, (), "You've been at it for an hour. Want to stand up for a bit?", 3, "voice A", "Later.", ()),
    (TWO, TABLE, "Shall I turn the light down a little?", 4, "voice B", "No, is okay.", ()),
    (ONE, (), "Is that a new mug?", 6, "voice A", "Yes, my sister give me.", ()),
    (TWO, TABLE, "How about a sip of water?", 5, "voice A", "Just had one.", ()),
    (ONE + AWAY, (), "Did the meeting go well?", 12, "voice A", "Not really.", ()),
    (ONE, (), "Do you want me to remind you about lunch?", 2, "voice A", "Yeah.", ()),
    (TWO, (), "Who's your friend?", 7, "voice A", "This is Marco, he works upstairs.", ()),
    (ONE, (), "What are you building there?", 18, "voice A", "Uh, a bird house, for the garden.", ()),
    (ONE + AWAY, (), "Shall I play something quiet?", 4, "somebody", "No music please.", ()),
    (TWO, TABLE, "Is it too bright for you?", 9, "voice A", "Little bit.", ()),
    (ONE, (), "Do you like the rain?", 5, "voice A", "I hate it.", ()),
    (ONE, ((33, "voice A", "Hey Lamp, set a timer for ten minutes."), (30, "you", "Ten minutes, starting now.")), "Is that for the pasta?", 3, "voice A", "For the eggs.", ()),
    (TWO, (), "Want to hear a joke?", 6, "voice B", "Not now, not now.", ()),
    (ONE + AWAY, (), "Are you cold? You've put your jacket on.", 10, "voice A", "I go out now.", ()),
    (ONE, (), "What's that song you were humming?", 15, "voice A", "Don't know, it was on the radio.", ()),
    (TWO, TABLE, "Would you like me to be quiet for a while?", 4, "voice A", "Yes please.", ()),
    (ONE, (), "Did you sleep well?", 7, "somebody", "So so.", ()),
    (ONE, (), "Shall we do the stretch now?", 20, "voice A", "Okay, let's go.", ()),
)
OTHER = (
    (TWO, TABLE, "Shall I turn the light down a little?", 6, "voice B", "They want two more changes.", ()),
    (TWO, TABLE, TALE, 5, "voice B", "That the logo is too small.", ()),
    (TWO, (), "How about a sip of water?", 7, "voice A", "Marco, did you move my chair?", ()),
    (ONE + AWAY, (), "Is that a new mug?", 9, "voice A", "Hello? Yes, this is Anna speaking.", ()),
    (TWO + AWAY, TABLE, "Want to hear a joke?", 4, "voice A", "Can you forward me their mail?", ()),
    (TWO, (), "Did the meeting go well?", 8, "voice B", "I'll be downstairs if you need me.", ()),
    (ONE + AWAY, ((25, "voice A", "Yes, I'm still here."), (18, "voice A", "Tuesday would work.")), "Shall I play something quiet?", 6, "voice A", "No, after three, I have the dentist.", ()),
    (TWO, TABLE, "Do you like the rain?", 11, "voice A", "Then let's call them after lunch.", ()),
    (TWO, (), "What are you building there?", 5, "voice B", "Pass me the small screwdriver, would you?", ()),
    (ONE, (), "Did you sleep well?", 14, "somebody", "Coming up next, the news at ten.", ()),
    (TWO, TABLE, "Would you like me to be quiet for a while?", 16, "voice B", "I told them Friday.", ()),
    (TWO + AWAY, (), "Shall we do the stretch now?", 6, "voice A", "Is the kitchen free?", ()),
    (ONE + AWAY, (), "Is it too bright for you?", 5, "voice A", "Mum, I'll ring you back in ten minutes.", ()),
    (TWO, (), "Who's your friend?", 9, "voice B", "So where do you keep the coffee?", ()),
    (TWO, TABLE, "Is that for the pasta?", 7, "voice A", "No, the other one, the blue folder.", ()),
    (TWO, (), "What's that song you were humming?", 12, "voice A", "Sit down, Marco, take the good chair.", ()),
    (ONE, (), "Do you want me to remind you about lunch?", 8, "somebody", "Good evening and welcome back to the show.", ()),
    (TWO, TABLE, "You've been at it for an hour. Want to stand up for a bit?", 5, "voice B", "No, they haven't paid yet.", ()),
    (TWO + AWAY, (), "Are you cold? You've put your jacket on.", 6, "voice B", "Shall we walk or take the bus?", ()),
    (TWO, TABLE, TALE, 13, "voice A", "Not before Monday, I think.", ((7, "voice B", "When do you need it?"),)),
)
# Said long after the question, to somebody else, with their talk in between (hear-m2: of 261 lines a day that would carry
# the sentence, 122 come 60 to 256 s after it).
MORNING = ((52, "voice A", "Did the parcel come?"), (47, "voice B", "It's downstairs, I think."), (21, "voice A", "Then I'll get it later."))
PLANS = ((140, "voice B", "We could go on Thursday."), (131, "voice A", "Thursday is full."), (64, "voice B", "And the week after?"), (58, "voice A", "Better."), (9, "voice B", "I'll write to them."))
LATE = (
    (TWO, (), "Shall I turn the light down a little?", 63, "voice B", "It's the big brown one.", MORNING),
    (TWO + AWAY, (), "Is that a new mug?", 70, "voice A", "Could you give me a hand with it?", MORNING),
    (TWO, TABLE, TALE, 90, "voice B", "No, leave it there.", MORNING),
    (ONE + AWAY, (), "Did the meeting go well?", 120, "voice A", "Yes, I got your message.", MORNING),
    (TWO, (), "How about a sip of water?", 150, "voice A", "Yes, do that.", PLANS),
    (TWO, (), "Do you like the rain?", 165, "voice A", "Tell them ten people.", PLANS),
    (TWO + AWAY, (), "Want to hear a joke?", 180, "voice B", "Not the small room again.", PLANS),
    (TWO, (), "Would you like me to be quiet for a while?", 200, "voice A", "Good, thanks.", PLANS),
    (ONE, (), "Did you sleep well?", 220, "somebody", "And now over to the weather.", PLANS),
    (TWO, (), "What are you building there?", 240, "voice A", "No, I don't think so.", PLANS),
)


def told(case, text):
    view, before, asked, ago, who, words, between = case
    said = sorted([*before, (ago, "you", asked), *between], key=lambda one: -one[0])
    lines = "".join(f'- {at} s ago, {by} said: "{line}"\n' if by != "you" else f'- {at} s ago, you said: "{line}"\n' for at, by, line in said)
    waits = f"You asked something {ago} s ago, and nobody has answered you yet.\n" if text == "waits" else ""
    return f'{view}Said before, oldest first:\n{lines}{waits}Just now, {who} said: "{words}"'


def ask(url, key, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    use = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    if argv == ["dry"]:
        print(told(REPLY[1], "now"), told(OTHER[19], "waits"), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(text, kind, n, case) for _ in range(ROUNDS) for kind, cases in (("reply", REPLY), ("other", OTHER), ("late", LATE)) for n, case in enumerate(cases) for text in ("now", "waits")]
    rows, used, late, lost = [], [0, 0], 0, 0
    for at, (text, kind, n, case) in enumerate(asks):
        try:
            said, into, out = ask(url, key, told(case, text), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", text, kind, n, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"text": text, "kind": kind, "n": n, "words": case[5], "said": said, "right": (word == "lamp") == (kind == "reply")})
        print("ok " if rows[-1]["right"] else "BAD", text.ljust(5), kind, case[5].ljust(44), repr(said[:30]), flush=True)
    print("\n| | replies, for the lamp | to somebody else, let be | the same, 60 to 240 s later |\n|---|---:|---:|---:|")
    for text in ("now", "waits"):
        counts = [[row["right"] for row in rows if row["text"] == text and row["kind"] == kind] for kind in ("reply", "other", "late")]
        print(f"| {text} | " + " | ".join(f"{sum(mine)} of {len(mine)}" for mine in counts) + " |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
