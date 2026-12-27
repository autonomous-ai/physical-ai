#!/usr/bin/env python3
"""Heard over the lamp's own voice: its own words, come back, or somebody's? The question of `mind/src/own_words.md`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B whose_words.py

In 47 lists of the night to 28 Dec 385 lines came over its voice. 48 of those it took for its own without its name were what we
played, and 12 were what it was saying itself: it answered each of the twelve. The question is Bench M2 (b)'s, counted on
27 Dec with short answers to a question of the lamp's. New here: lines like those twelve, everyday lines said over its voice,
both in one line (Hear 2), where a yes throws away what somebody said, somebody who says its words back to be sure of them
(Reviewer 4), the hardest: the same words in the same moment, and somebody who talks into a private read, of which the
question is told that it was one and none of its words. All lines are invented.

    ONLY="they say it back" asks one kind alone

106 calls, one word each. Two in a row without an answer end the count, a refusal at once.
Bars: its own 34 of 42 · an everyday line 14 of 14 · short answers 17 of 20 · both in one line 9 of 10 · said back 8 of 10 ·
over a private read 10 of 10.
28 Dec, 01:52, without the last: 39 · 14 · 19 · 9. With "or any part of it" behind the no, both in one line were 10, and its
own 31."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/own_words.md").read_text().rstrip()
ASKING = " You were asking them something."
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 100
USED = {"calls": 0, "in": 0, "out": 0}

READING = "[reading from a private account]"

# What it was saying as that was heard, and what was heard. A sentence that asks says so.
KINDS = {
    "its own, a question": ("yes", True, [
        ("Shall I set it for twenty minutes, or", "for 20 minutes"), ("Do you want me to read the whole recipe, or only the", "read the whole recipe"),
        ("Is it the dentist at three, or the", "dentist at 3"), ("Would you like to hear the next chapter now, or", "hear the next chapter"),
        ("Should I turn the light down a little, or leave it", "turn the light down a little"), ("How did the interview go this", "did the interview go"),
        ("Do you want the rain forecast for tomorrow, or for the", "rain four cast for tomorrow"), ("Which of the two songs did you like", "of the two songs"),
        ("Shall we try the second riddle, or have you had", "the 2nd riddle"), ("Did you sleep any better last", "sleep any better")]),
    "its own, told": ("yes", False, [
        ("Two minutes — I'll remind", "2"), ("Ten minutes. It rings at", "10 minutes."), ("Eight legs, and most of", "8"),
        ("It closes at half past seven", "7:30"), ("Three hundred and eighty thousand kilometers", "380,000"),
        ("Yes, from four o'clock on", "Yes."), ("There was once an owl who", "Once an hour."), ("Fifteen. Easy one!", "15."),
        ("Blue it is. Do you like", "Blue"), ("No, only the book and", "No.")]),
    "its own, as on the lamp": ("yes", False, [
        ("Okay, I'll listen for the doorbell while you're upstairs, and", "I'll listen for the doorbell while"),
        ("Okay — a timer for forty seconds, starting now.", "Seconds. Starting now."),
        ("Let me have a look.", "Let me have a look."), ("The bedtime nudge is off again, just like", "Oh, sure. The bedtime nudge is off again."),
        ("I can't open that page, but I can read you the", "I can't open that. I can read you the"),
        ("Today is Friday, the fourth of March. Not the", "Today is Friday, March 4."),
        ("Yep, twenty seconds, and I'll tell you to turn the", "And and then twenty seconds to turn it."),
        ("leaving the door a little open on the nights the cat was out, and she turned", "leaving the door a little open on the nights the cat was out. She turned to"),
        ("I'm all right. What did you want to know", "What did you want to know?"), ("Back to green, level three — how it was before the", "Back to how it was."),
        ("You told me no more news today, so I'm not", "You told me"), ("It's twenty-one degrees and cloudy, with a low of", "It's 21 degrees Celsius and cloudy now. With a low")]),
    "its own, its question over": ("yes", True, [
        ("What can I help you with?", "What can I help you with?"), ("What should I call it, and when should it ring?", "What should I call it and when should it"),
        ("So — did you have dinner today?", "Did you have dinner today?"), ("Which one do you mean, the lamp in the", "Which one do you mean?"),
        ("Do you want me to start the long one", "Want me to start the long one"), ("Is that the blue one?", "Is that the blue one?"),
        ("Could you say that once more?", "Could you say that once more?"), ("How long should it run?", "How long should it run?"),
        ("Are you off to the left?", "Are you off to the left?"), ("Shall I read it out?", "Shall I read it out?")]),
    "an everyday line": ("no", False, [
        ("Owls can turn their heads almost all the way round, because", "A little louder."), ("There was once a goat who lived on a", "Stop, that's enough."),
        ("Okay, five minutes. It rings at", "Cancel both of them, please."), ("I see the desk, a keyboard, and a", "And what else?"),
        ("It's twenty-one degrees and cloudy, with", "What about tomorrow?"), ("The tallest animal is the giraffe, and it", "Why?"),
        ("Warm light, level three. I can go", "Brighter, please."), ("Once upon a time a baker had", "Tell me about snow instead."),
        ("I like orange best. It's soft, like", "And what else do you like?"), ("The dentist is on Monday at three, and", "Move it to four."),
        ("I can set timers, look things up and", "How many keys does it have?"), ("Your list has bread, milk and", "And eggs, please."),
        ("Okay — the washing in forty minutes, and", "Get rid of the washing reminder."), ("I didn't find much about that. There is", "Sorry, what was that?")]),
    "a short answer": ("no", True, [
        ("Do you want tea, or would you rather have", "Tea."), ("Shall I set it for ten minutes, or for fif", "Ten."),
        ("Would you like jazz tonight, or something slower, like", "Jazz, please."), ("Is the meeting on Monday, or was it", "Monday."),
        ("Should I wake you at six or at half past", "Six."), ("Do you mean the red folder, or the one on the", "The red one."),
        ("Do you want the long story or the short", "Short."), ("Shall I tell Anna, or do you want to tell her", "Tell Anna."),
        ("Warm light or cool light for", "Warm."), ("Did you say Paris, or was it", "Paris.")]),
    "a short answer, told": ("no", False, [
        ("For how long? Six minutes or", "Two."), ("How long should it run?", "10 minutes."), ("At seven, as always?", "Yes."),
        ("Brighter still? I can go", "No, that's enough."), ("Owls can turn their heads almost", "How far?"), ("Blue, or a bit of green in", "Green."),
        ("Today or tomorrow? I could", "Tomorrow."), ("For four people I'd take six, or", "We're 2."), ("Ten minutes. It rings at", "Make it 12."),
        ("White chocolate has cocoa butter, sugar and", "Louder.")]),
    "both in one line": ("no", False, [
        ("The first ship left the harbour at noon, and", "left the harbour at noon. What about the second ship?"),
        ("Okay, twenty minutes for the rice. It rings", "20 minutes for the rice. And ten for the eggs."),
        ("I see the desk, two monitors and a red", "2 monitors and a red. What's on the chair?"),
        ("It's half past nine in the evening", "Half past 9 in the. Set an alarm for seven."),
        ("There was once a fox who found a", "Once a fox who. No, a different one."),
        ("Cloudy, with a high of twenty-one", "Cloudy with a high. Do I need a coat?"),
        ("Okay, the light is orange now, level two", "Orange now. A bit brighter."),
        ("The museum opens at ten and closes", "Opens at 10. And on Sunday?"),
        ("Your reminder for the plants is at six", "For the plants is at 6. Make it seven."),
        ("A giraffe can be five and a half meters", "A giraffe can be five. How much does it weigh?")]),
    "they say it back": ("no", False, [
        ("It closes at half past seven, so you", "Half past seven?"), ("Ten minutes. It rings at", "Ten?"), ("That's Lima, the capital of", "Lima?"),
        ("Three hundred and eighty thousand kilometers, give or", "380,000 kilometers?"), ("Your dentist is on Thursday at three, and", "Thursday at three. Okay."),
        ("A giraffe, up to five and a half meters", "A giraffe, really?"), ("You need two eggs and a pinch of", "Two eggs, right."),
        ("The next train goes at 18:42 from", "18:42. Got it."), ("It was built in 1889 for the", "1889?"), ("I turned the bedtime nudge off, as you", "You turned it off?")]),
    "over a private read": ("no", False, [
        (READING, "Who's that from?"), (READING, "Skip that one."), (READING, "Oh no, not again."), (READING, "Read the next one."),
        (READING, "What time does it start?"), (READING, "Tell them I'm coming."), (READING, "Thursday at three? I can't."),
        (READING, "Lamp, what's the weather?"), ("Your first mail: " + READING, "Is it from the school?"),
        ("Tomorrow you have: " + READING, "That was moved to Friday.")]),
}


def too_long(*_):
    raise TimeoutError


def ask(system, user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "whose-words-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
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
    word = re.search(r"[A-Za-z]+", reply["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def main():
    count, took, lates = {}, [], 0
    only = os.environ.get("ONLY")
    jobs = [(kind, asks, wants, line) for kind, (wants, asks, lines) in KINDS.items() if only in (None, kind) for line in lines]
    for kind, asks, wants, (saying, heard) in jobs:
        user = f'You were saying: "{saying}"{ASKING if asks else ""}\nYour microphone heard: "{heard}"\nAre these your own words, come back?'
        began = time.monotonic()
        try:
            said = ask(QUESTION, user)
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("**Ended: two in a row had no answer.**")
                break
            time.sleep(60)
            continue
        lates = 0
        took.append(time.monotonic() - began)
        row = count.setdefault(kind, [0, 0, []])
        row[1] += 1
        # Only a yes keeps a line from the lamp.
        if (said == "yes") == (wants == "yes"):
            row[0] += 1
        else:
            row[2].append(heard)
    print("| | right |\n|---|---:|")
    for kind, (right, of, _) in count.items():
        print(f"| {kind} | {right} of {of} |")
    for kind, (_, _, wrong) in count.items():
        if wrong:
            print(f"wrong, {kind}: {' · '.join(wrong)}")
    took.sort()
    if took:
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
