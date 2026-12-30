#!/usr/bin/env python3
"""Which rest of the answers it was cut off in do they want now, if any? The question of `mind/src/rest_later.md`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B since_then.py

On the lamp (27 Dec, 23:26) "Hey Lamp, can you hear me?" was answered with the rest of a story from two and a half minutes
before, with a timer asked for in between. Each kept rest was asked of by itself, as if it had been cut just now, and a line
waited for the slowest of them. So one question asks of all, newest first, each with how long ago it was, and with what was
said since.
`rest_later.md` is that question. A line right after the cut keeps its own (`rest.md`), of that one answer: "a bit louder"
is said there, and one wording for both moments lost lines of either: 40 of 44, 22 of 24, 20 of 20, and 53 of the sixty
`rest.md` was made on (28 Dec). Here three are kept, 1 to 11 minutes old, and the one they come back to is any of the three.
- **Something else,** 78. **Bar: 75.**
- **They come back to it,** 24. **Bar: 23, and the right one of the three.**
- **Nothing named,** twelve bare ones ("Go on.") with one rest kept and one other question since. **Bar: 11.**
Since 29 Dec it is asked without thinking first, and says in a few words what they talk about before its one word: 76 of 78, 24 of 24,
11 of 12, and on Mood 2's 28 new lines 28. Before that it thought first. Played on 28 Dec at 00:52, without the last twelve: 78 of 78 and 24 of 24. ONLY=bare asks those twelve alone.
114 short calls, one after the other. The first may take 60 s, each other 20; after a late one a minute's wait; two in a row
or a refusal end the run. The first forty of "something else" and the first twelve of the others are Builder #2's. Every
line is invented, and every answer is printed.
"""

import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
WHICH = (HERE.parents[2] / "crates/mind/src/rest_later.md").read_text(encoding="utf-8").rstrip()
ANSWERS = [
    ("Tell me a story.", "There was a village at the end of a long road. Every evening a woman walked down to the river with an empty basket. The children asked her what it was for. She said it was for whatever the water would bring. One night it brought a shoe, the next a wooden spoon. And after a year she had enough for a whole kitchen."),
    ("Why is the sky blue?", "Sunlight has every colour in it. The air scatters the blue far more than the red, so blue comes at you from everywhere. In the evening the light has a longer way, and mostly red is left."),
    ("How do I get wax off a table?", "Let it go hard first, or put some ice on it. Then lift it off with a plastic card. What's left comes off with a warm cloth and a drop of soap."),
    ("What should I pack for two days in the hills?", "A warm layer, a rain jacket and shoes that have seen a hill before. Water and something salty. And a small torch, as it's dark by six."),
    ("How does a fridge work?", "It doesn't make cold, it carries heat out. A liquid turns to gas inside and takes the warmth along. At the back it gives it off again, so it's warm there."),
    ("How do I fall asleep faster?", "Same time every night, that helps most. Keep the room cool and the phone outside it. And if you lie awake for long, get up for a while."),
]
ELSE = [
    "Good morning!", "What's the weather tomorrow?", "Set a timer for ten minutes.", "I'm home!", "Turn the light on, please.",
    "What time is it?", "Remind me to call the bank at four.", "How do you spell necessary?", "I had such a long day.",
    "Play some music.", "Can you look at this? What is it?", "Good night.", "What's seven times eighteen?", "Make it a bit warmer in here.",
    "Who was at the door earlier?", "I got the job!", "How are you?", "Is it going to rain?", "Tell me a joke.", "Thanks!",
    "Add milk to the list.", "Are you there?", "I'm off, see you later.", "What did I ask you to remind me of?", "Do you like cats?",
    "It's cold today.", "What's on my calendar tomorrow?", "Turn it off, please.", "Look, I painted this.", "What can you do?",
    # Over music, or on a call.
    "Turn the music up a bit.", "Louder, I love this song!", "Not so loud, I'm on the phone.", "Next song, please.",
    # To somebody else in the room.
    "And then she just left, can you believe it?", "Go on, sit down, I'll make tea.", "Yes, I'm still here, tell me.", "Come on, finish your plate.",
    "Really? What did he say?", "Hold on, I'll ask them.",
]
BACK = [
    (0, "Sorry, that was my sister on the phone. Go on with the story."), (0, "So what did the river bring her?"),
    (0, "Where were we with that story?"), (1, "Okay, I'm back. You were saying, about the sky?"),
    (1, "And why is it red in the evening then? You didn't get to that."), (2, "Right, the wax is hard now. What comes next?"),
    (2, "You were telling me about the wax, go on."), (3, "Back to packing. What else should I take?"),
    (3, "Sorry, the door. You were at the warm layer, and then?"), (4, "You never finished about the fridge."),
    (5, "What was the rest of that, about falling asleep?"), (0, "I want to hear how it ends now, the one with the basket."),
]
THERE = ["Can you hear me?", "Are you awake?", "Hello? Are you listening?", "Hey, how are you doing today?"]
NEW_ELSE = [
    "What's the date today?", "Did anyone call while I was out?", "Make it red.", "Put bread on the shopping list.",
    "How long is left on the timer?", "Can you see me?", "Are you okay?", "Stop the music.", "What's your name again?",
    "I'm hungry.", "Which is bigger, Peru or Chile?", "Wake me at seven.", "It's too bright.", "Do you know my name?", "Hey.",
    "Look to the left.", "What's that smell?", "My back hurts today.", "Dance for me!", "Cancel the timer.",
    "Was that the doorbell?", "I missed you today.", "Turn off, I'm going to bed.", "Who won the game last night?",
    # Written with this question, before its count.
    "Is there any milk left?", "Read me the first thing on my list.", "Can you hold still for a second?", "I'm back from the shop.",
    "How warm is it in here?", "Tell me something nice.", "Why are you so quiet?", "Say hello to my mother.",
    "Remind me to water the plants.", "Do you think it's too late for coffee?",
]
NEW_BACK = [
    (0, "What did she do with the basket?"), (0, "You stopped in the middle of the story, keep going."),
    (1, "So, the sky, finish that."), (2, "Okay, I've got the ice. Now what?"), (2, "Tell me the rest about the wax."),
    (3, "What else goes in the bag for the hills?"), (4, "And the fridge, where does the heat go?"),
    (5, "Let's get back to the sleeping tips."),
    # Written with this question, before its count.
    (0, "I'm listening again, how does the story go on?"), (4, "Finish the thing about the fridge, please."),
    (1, "What else about the sky?"), (3, "The packing list, what came after the shoes?"),
]
# Said to the one rest that is kept, one other question later, with nothing named (Reviewer 4, 28 Dec).
BARE = ["Go on.", "And then?", "Keep going, please.", "Sorry. You were saying?", "Okay, continue.", "Carry on.", "What happened next?",
        "Where were we?", "So, how does it go on?", "Sorry about that. Go ahead.", "Tell me the rest.", "What came after that?"]
AGES = [(1, 1), (3, 2), (5, 3), (9, 6)]
SINCE = [
    ("Set a tea timer for three minutes.", "Three minutes for the tea."), ("What's the capital of Peru?", "Lima."),
    ("Can you turn your light down a bit?", "There, a bit softer."), ("Is it cold outside?", "Eight degrees, so take a jacket."),
    ("How many legs does a spider have?", "Eight, all of them busy."),
]
# As the mind tells it, with a face to go by and without.
HEAD = "What was said and what happened lately, oldest first"
WHO = [("they said", ""), ("someone said", ' ("someone said" is whoever you can\'t tell by their face: the one here now, or another)')]
MOST_OUT = 1000
FIRST_S, WITHIN_S = 60, 20
USED = {"calls": 0, "in": 0, "out": 0}


def cut(answer):
    words = answer.split()
    return " ".join(words[: len(words) // 3]), " ".join(words[len(words) // 3:])


def quoted(words):
    return '"' + " ".join(words.split()).replace('"', "'") + '"'


def lines():
    said = [("something else", at % 6, words, False) for at, words in enumerate(ELSE + THERE)]
    said += [("something else, new", at % 6, words, False) for at, words in enumerate(NEW_ELSE)]
    said += [("they come back to it", of, words, True) for of, words in BACK + NEW_BACK]
    for at, (kind, of, words, wants) in enumerate(said):
        ago, then = AGES[(at + at // 6) % 4]
        (asked, answered), (who, how), place = SINCE[at % 5], WHO[at % 2], at % 3
        since = f'{HEAD}{how}:\n- {then} min ago, {who}: "{asked}"\n- {then} min ago, you said: "{answered}"'
        whose = [(of + 1) % 6, (of + 2) % 6]
        whose.insert(place, of)
        rests = [(f"{ago + later} min ago", ANSWERS[one][0], *cut(ANSWERS[one][1])) for later, one in enumerate(whose)]
        yield {"kind": kind, "words": words, "since": since, "rests": rests, "wants": str(place + 1) if wants else "none"}
    for at, words in enumerate(BARE):
        about, answer = ANSWERS[at % 6]
        (asked, answered), (who, how) = SINCE[at % 5], WHO[at % 2]
        since = f'{HEAD}{how}:\n- 20 s ago, {who}: "{asked}"\n- 15 s ago, you said: "{answered}"'
        yield {"kind": "nothing named", "words": words, "since": since, "rests": [("50 s ago", about, *cut(answer))], "wants": "1"}


def which(one):
    """The question, as `ask_which` fills it."""
    rests = one["rests"]
    told = "\n".join(
        f"{n}. {ago}. They had said: {quoted(about)}\n   They heard: {quoted(heard)}\n   They have not heard yet: {quoted(unheard)}"
        for n, (ago, about, heard, unheard) in enumerate(rests, 1))
    text, left = "", WHICH
    for place, words in (
        ("{these}", "an answer" if len(rests) == 1 else f"{len(rests)} answers, the newest first"), ("{rests}", told),
        ("{since}", one["since"]), ("{words}", quoted(one["words"])),
        ("{numbers}", ", ".join(str(n) for n in range(1, len(rests) + 1)) + " or "),
    ):
        before, left = left.split(place, 1)
        text += before + words
    return text + left


def too_long(*_):
    raise TimeoutError


def ask(text):
    body = {"model": os.environ["TALK"], "messages": [{"role": "user", "content": text}], "max_tokens": MOST_OUT,
            **json.loads(os.environ.get("THINKS", '{"temperature": 0, "chat_template_kwargs": {"enable_thinking": false}}'))}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "said-again-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"].get("content") or ""


def main():
    rows, lates = [], 0
    only = os.environ.get("ONLY") == "bare"
    for one in (one for one in lines() if not only or one["kind"] == "nothing named"):
        row = {"kind": one["kind"], "words": one["words"], "wants": one["wants"]}
        began = time.monotonic()
        try:
            said = ask(which(one))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("\n**Ended: two in a row had no answer.**")
                break
            time.sleep(60)
            continue
        lates = 0
        # The word stands behind what it says first, on the next line; all in one line, it is the last.
        told = [words for line in said.lower().splitlines() if (words := re.findall(r"[^\W_]+", line))]
        # Without a clear number no rest is said.
        answer = "" if not told else told[1][0] if len(told) > 1 else told[0][-1]
        row.update(answer=answer, took=round(time.monotonic() - began, 1))
        row["right"] = (answer if answer.isdigit() else "none") == one["wants"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | played | right | took, in the middle | nine in ten | the longest |\n|---|---:|---:|---:|---:|---:|")
    for kind in dict.fromkeys(row["kind"] for row in rows):
        some = [row for row in rows if row["kind"] == kind]
        took = sorted(row["took"] for row in some)
        print(f"| {kind} | {len(some)} | {sum(row['right'] for row in some)} | {took[len(took) // 2]} s | "
              f"{took[len(took) * 9 // 10]} s | {took[-1]} s |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
