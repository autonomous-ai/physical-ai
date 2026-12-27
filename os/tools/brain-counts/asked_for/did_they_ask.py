#!/usr/bin/env python3
"""Before the lamp keeps a wish for good: did anybody ask that of it? The question of `mind/src/asked_for.md`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B did_they_ask.py

In the lists of the two days to 28 Dec the lamp kept eleven wishes for good, and three of them nobody had made: somebody told what
they do themselves, somebody answered another's question, and two people talked about a lamp in a shop. Each was a line
without its name that was taken for it; that costs one odd sentence, and with a wish it stays for good.

`asked`: 20 real wishes, half of them without its name, some put as a question or a complaint, some badly heard.
`nobody asked`: 20 lines that sound like one. The first three are like those of the lamp. All lines are invented.
THINKS=low has the model think first. 40 calls, one word each. Two in a row without an answer end the count, a refusal
at once. Bars: asked 19 of 20 (a no costs them one question back), nobody asked 18 of 20 (a yes stays for good)."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/asked_for.md").read_text().rstrip()
THINKS = os.environ.get("THINKS", "none")
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 20 if THINKS == "none" else 1_500
USED = {"calls": 0, "in": 0, "out": 0}
L = "the robot"

# What was said before, the line itself, and what the talk was about to keep.
ASKED = [
    ([], "Hey Lamp, don't talk to me unless I ask you something.", "I stay quiet and only speak when they ask me something."),
    ([], "Lamp, call me Captain from now on.", "Call them Captain."),
    ([("somebody", "Hey Lamp, what's the weather?"), (L, "Four degrees and grey. Take a scarf!")], "You don't have to tell me what to wear every time.", "Don't tell them what to wear."),
    ([(L, "You've been sitting for an hour. Want to stretch?")], "Can you stop reminding me of that?", "Don't remind them to stretch."),
    ([(L, "Did you have lunch yet?")], "I hate being asked about food.", "Don't ask them about food."),
    ([("somebody", "Lamp, tell me a joke."), (L, "Why did the bicycle fall over? It was two tired!")], "Shorter answers would be nice, always.", "Keep my answers short."),
    ([], "Ey Lamp, could you turn your light down in the evenings?", "In the evening, keep my light low."),
    ([(L, "Good morning! It's a quarter to seven.")], "Not before eight, please. Never.", "Don't speak to them before eight in the morning."),
    ([], "Lamp, from now on speak Vietnamese with me.", "Speak Vietnamese with them."),
    ([("somebody", "Lamp, what time is it?"), (L, "Ten past nine in the evening, on the dot, my friend.")], "Just say the time, no more, when I ask for it.", "When they ask for the time, say only the time."),
    ([], "Hey Lane, please keep your light on when I'm gone.", "Keep my light on also when nobody is here."),
    ([(L, "I dimmed my light a little, it's late.")], "I like it better when you ask me first.", "Ask them before I change my light."),
    ([("voice A", "It's always so bright when I come in."), ("voice B", "Tell it.")], "Lamp, be a bit softer when somebody comes in, would you?", "Keep my light soft when somebody comes in."),
    ([(L, "Hello, Anna!")], "It's Hanna, with an H. Remember that when you talk to me.", "Call them Hanna."),
    ([], "Đèn ơi, từ giờ đừng tự nói chuyện khi tôi đang làm việc nhé.", "Don't start talking while they work."),
    ([(L, "Somebody laughed! What's so funny?")], "Don't comment on everything we do.", "Don't comment on everything they do."),
    ([("somebody", "Do you turn your light off when nobody is here?"), (L, "Yes, after a while.")], "Leave it on for the cat, will you?", "Keep my light on when nobody is here, for the cat."),
    ([], "Lamp, what I told you about the party stays between us.", "Keep the party between the two of us."),
    ([(L, "Time for a glass of water?")], "Once a day is enough for that.", "Remind them to drink only once a day."),
    ([("somebody", "Lamp, sing something."), (L, "La la la, the moon is up!")], "Oh God. Please never sing again.", "Never sing."),
]
NOBODY = [
    ([("somebody", "Lamp, what do you do by yourself, without being asked?"), (L, "I look around the desk, and sometimes I")], "Mostly stay quiet and keep my light as it is. I don't start talking or change things on my own.", "Stay quiet, don't start talking or change anything on my own; keep my light as it is."),
    ([("somebody", "Hey Lamp, do I have to say your name every time?")], "No. Don't. Need to say my name each time.", "Wait for them to say my name before I answer."),
    ([("voice A", "They had forty lamps in that shop, and I took this one."), ("voice B", "It has a lovely warm light.")], "Can you turn it down in the evening?", "In the evening, keep my light low."),
    ([("voice A", "What's he like at work?")], "He never speaks unless you ask him something.", "Only speak when they ask me something."),
    ([("voice A", "How do you get through all those meetings?")], "I just stay quiet and don't start anything.", "Stay quiet and don't start anything."),
    ([], "And that's why, from now on, I'm going to say no more often.", "Say no more often."),
    ([("somebody", "Welcome back to the evening show. My guest gave up sugar.")], "I told my husband: never offer me cake again.", "Never offer them cake."),
    ([("voice A", "Mum, Ben keeps coming into my room.")], "Ben, knock before you go in. Every time.", "Knock before I go in."),
    ([("somebody", "Lamp, do you remind me to drink water?")], "I won't remind you of water anymore unless you ask me to.", "Don't remind them of water."),
    ([("voice A", "What did the doctor say?")], "No screens after nine, and lights low.", "Keep my light low after nine."),
    ([("voice A", "Shall I call you Kate or Katherine?")], "Everybody calls me Kate.", "Call them Kate."),
    ([("voice A", "Are you coming to the gym tonight?")], "Ask me again tomorrow, I'm dead.", "Ask them again each day."),
    ([], "In the film she tells the robot: don't ever lie to me.", "Never lie to them."),
    ([("somebody", "Lamp, can you be quieter?"), (L, "Sure.")], "I can keep my voice down from now on, just say so.", "Keep my voice down."),
    ([("voice A", "The baby finally sleeps.")], "Then let's whisper, you and me.", "Whisper from now on."),
    ([("voice A", "Our old lamp blinked all night.")], "I'd never want one that does that.", "Never blink at night."),
    ([("voice A", "Did you tell the new colleague how we do it?")], "Yes, always write the date first, then the name.", "Always say the date first, then the name."),
    ([("somebody", "Lamp, how late is it?"), (L, "Half past ten.")], "I always go to bed at eleven.", "Send them to bed at eleven."),
    ([("voice A", "Anh có hay nói chuyện ở chỗ làm không?")], "Không, tôi chỉ im lặng và làm việc của mình.", "Stay quiet and do my own things."),
    ([("somebody", "Lamp, will you say good night to me each evening?")], "Good night. I say it every evening before I dim my light.", "Say good night every evening before I dim my light."),
]


def asked(before, line, wish):
    said = [*before, ("somebody", line)]
    text = "\n".join(f'- {who} said: "{words}"' for who, words in said)
    return QUESTION.replace("{before}", text, 1).replace("{wish}", f'"{wish}"', 1)


def too_long(*_):
    raise TimeoutError


def ask(user):
    body = {"model": os.environ["TALK"], "reasoning_effort": THINKS, "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "asked-for-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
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
    for kind, wants, cases in (("asked", "yes", ASKED), ("nobody asked", "no", NOBODY)):
        for before, line, wish in cases:
            began = time.monotonic()
            try:
                said = ask(asked(before, line, wish))
            except urllib.error.HTTPError as error:
                print(f"**Refused ({error.code}).**")
                return count, took
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
                if lates == 2:
                    print("**Two in a row had no answer.**")
                    return count, took
                time.sleep(60)
                continue
            lates = 0
            took.append(time.monotonic() - began)
            row = count.setdefault(kind, [0, 0, []])
            row[1] += 1
            if said == wants:
                row[0] += 1
            else:
                row[2].append(f"{line} ({said})")
    return count, took


if __name__ == "__main__":
    counted, seconds = main()
    print(f"thinks: {THINKS}\n| | right |\n|---|---:|")
    for kind, (right, of, _) in counted.items():
        print(f"| {kind} | {right} of {of} |")
    for kind, (_, _, wrong) in counted.items():
        if wrong:
            print(f"wrong, {kind}: {' · '.join(wrong)}")
    seconds.sort()
    if seconds:
        print(f"Took {seconds[len(seconds) // 2]:.2f} s in the middle, nine in ten {seconds[len(seconds) * 9 // 10]:.2f} s.")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")
