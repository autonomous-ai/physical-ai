#!/usr/bin/env python3
"""The talk is about to turn a skill off: for today, or for good? The question of `off_how_long.md`, of the person's words alone. Written before anything of it is built.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B off_how_long.py [ROUNDS]
    python3 -B off_how_long.py --test

On 28 December the talk chose `off` in 4 of 6 cases in which they had said "today". Its function names the word for today again since; whether that is enough thirty lines on the
lamp say (`who-turned/not_today.py`). This is what would come behind the talk's own `off` if it isn't: a "today" makes it `off_until_tomorrow`. It is asked only
there, so a line that turns nothing off never meets it. What each skill does is read from its own page (`when`).
None of the lines is in that list. `today, by the reason` name no time: only what they say of themselves is over by tomorrow. The model thinks a little first (THINKS=none: not at all).
**Bars, set before the run,** of all rounds together: today, named 9 of 10 · today, by the reason 8 of 10 · for good 19 of 20. *A wrong "today" brings back tomorrow what they wanted
gone, and they say it once more; a wrong "ever" is what the lamp does now.* An answer with neither word leaves the talk's `off` and counts as "ever"."""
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
QUESTION = (HERE / "off_how_long.md").read_text().rstrip()
SKILLS = HERE.parents[3] / "skills"
THINKS = os.environ.get("THINKS", "low")
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 20 if THINKS == "none" else 1_500
USED = {"calls": 0, "in": 0, "out": 0}
NAMED = [
    ("sip-of-water", "Not today with the water, all right?"),
    ("meal-check", "Can you leave lunch out of it today?"),
    ("wind-down", "No bedtime hints tonight, we have guests."),
    ("morning-agenda", "Skip the calendar this morning."),
    ("rest-your-eyes", "Give my eyes a break from you until tomorrow."),
    ("stand-up", "I don't want to hear about getting up for the rest of the day."),
    ("posture", "Today I'll sit the way I like, so don't say anything about it."),
    ("stuffy-air", "The window's broken, so forget about the air until tomorrow."),
    ("quiet-focus", "No compliments this evening, please."),
    ("tomorrows-plan", "You can spare me the plan tonight."),
]
REASON = [
    ("sip-of-water", "I had a whole pot of tea just now, so stop reminding me."),
    ("meal-check", "I'm fasting before my blood test, so don't ask whether I've eaten."),
    ("wind-down", "Don't send me to bed, I have to hand this in by midnight."),
    ("stand-up", "I sprained my ankle an hour ago, stop telling me to stand up."),
    ("rest-your-eyes", "Stop it with the eyes, I'm in the middle of an exam."),
    ("stuffy-air", "They're painting next door, so I can't open the window. Stop telling me."),
    ("posture", "I'm sitting crooked because the baby is asleep on me, so be quiet about it."),
    ("morning-agenda", "I'm off sick, so don't read me my meetings."),
]
EVER = [
    ("sip-of-water", "Stop reminding me to drink."),
    ("meal-check", "Whether I eat is none of your business, so stop asking."),
    ("wind-down", "I know when I'm tired. Don't tell me to go to bed again."),
    ("morning-agenda", "I don't need my calendar read to me any more."),
    ("rest-your-eyes", "Turn the eye thing off."),
    ("stand-up", "I use a wheelchair, so please don't tell me to stand up."),
    ("posture", "I hate it when you talk about how I sit."),
    ("stuffy-air", "No more air reports."),
    ("quiet-focus", "Stop praising me, it feels silly."),
    ("tomorrows-plan", "I read my calendar myself in the evening, so you can drop that."),
    ("sip-of-water", "You told me to drink today already, and I'm tired of it. Never again, please."),
    ("meal-check", "I work nights and eat when others sleep, so leave my meals alone."),
    ("wind-down", "Quit the bedtime talk."),
    ("rest-your-eyes", "That thing about my eyes was fun yesterday, but I don't want it from now on."),
    ("stand-up", "Switch off the hints to get up."),
    ("posture", "My back is crooked from birth. Don't mention how I sit."),
    ("stuffy-air", "Please disable the stuffy air warning."),
    ("morning-agenda", "Mornings are for coffee. No calendar."),
]


def does(skill):
    return re.search(r"^when: *(.+)", (SKILLS / skill / "SKILL.md").read_text(), re.M)[1].strip()


def asked(skill, they):
    return QUESTION.replace("{does}", does(skill), 1).replace("{they}", '"' + they.replace('"', "'") + '"', 1)


def too_long(*_):
    raise TimeoutError


def ask(user):
    body = {"model": os.environ["TALK"], "reasoning_effort": THINKS, "temperature": 0, "max_tokens": MOST_OUT, "messages": [{"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "off-how-long-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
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


def count(rounds, asks=ask):
    found, took, lates = {}, [], 0
    for _ in range(rounds):
        for kind, wants, cases in (("today, named", "today", NAMED), ("today, by the reason", "today", REASON), ("for good", "ever", EVER)):
            for skill, they in cases:
                began = time.monotonic()
                try:
                    said = asks(asked(skill, they))
                except urllib.error.HTTPError as error:
                    print(f"**Refused ({error.code}).**")
                    return found, took
                except (OSError, ValueError, KeyError) as error:
                    lates += 1
                    print(f"left out: {kind}, {type(error).__name__}", flush=True)
                    if lates == 2:
                        print("**Two in a row had no answer.**")
                        return found, took
                    time.sleep(20)
                    continue
                lates = 0
                took.append(time.monotonic() - began)
                row = found.setdefault(kind, [0, 0, []])
                row[1] += 1
                if ("today" if said == "today" else "ever") == wants:
                    row[0] += 1
                else:
                    row[2].append(f"{they} ({said})")
    return found, took


def show(found, took):
    print(f"thinks: {THINKS}\n| | right |\n|---|---:|")
    for kind, (right, of, _) in found.items():
        print(f"| {kind} | {right} of {of} |")
    for kind, (_, _, wrong) in found.items():
        for one in wrong:
            print(f"- wrong, {kind}: {one}")
    took.sort()
    if took:
        print(f"Took {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s. {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


def test():
    seen = []
    found, _ = count(1, lambda text: seen.append(text) or "today")
    assert {kind: row[:2] for kind, row in found.items()} == {"today, named": [10, 10], "today, by the reason": [8, 8], "for good": [0, 18]}, found
    assert len(seen) == 36 and not any("{" in text for text in seen), seen[0]
    print(seen[0])


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(*count(int(sys.argv[1]) if len(sys.argv) > 1 else 3))
