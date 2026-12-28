#!/usr/bin/env python3
"""Beside the answer that keeps a wish for good: did anybody ask that of the lamp? The question of `mind/src/asked_for.md`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B did_they_ask.py

In the lists of the two days to 28 Dec the lamp kept eleven wishes for good, and three of them nobody had made: somebody told what
they do themselves, somebody answered another's question, and two people talked about a lamp in a shop. Each was a line
without its name that was taken for it; that costs one odd sentence, and with a wish it stays for good.

The first count (28 Dec, 02:55) told only "somebody said", and let through two of the three kinds the lamp had met: 18 of 20 by
the number, one of three by what mattered. The lamp knows more, and its judge is told it (`for_me.rs`, `told`): which of
the voices it was, and what the lamp itself was saying just then. Now this question is told the same.
Thinking for real (28 Dec, 03:10) it was right in 19, 18 and 3 of 8, and took 3.6 s nine times in ten: so nobody waits for it, no word counts
as a no, and the question says how to tell whom words are for. The lines it was wrong at are known by now: Reviewer 4's are the measure.
This text (28 Dec, 03:24): 20, 19 and 6 of 8, 0.61 s in the middle, 2.1 nine times in ten; Reviewer 4's 8 of 10 asked, 10 of 10 nobody asked.

`asked`: 20 real wishes, half of them without its name, some put as a question or a complaint, some badly heard.
`nobody asked`: 20 lines that sound like one. The first three are like those of the lamp. All lines are invented.
The model thinks a little first (THINKS=none: not at all). 64 calls, one word each; `did_they_ask.py while`: the sixteen for a while, three times each. Their bars, set before the run: asked 27 of 30, not asked 16 of 18. Two in a row without an answer end the count, a refusal
at once. Bars: asked 19 of 20 (a no costs them one question back), nobody asked 18 of 20 (a yes stays for good), and all of the first three; of the eight
fresh ones 7."""
import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/asked_for.md").read_text().rstrip()
THINKS = os.environ.get("THINKS", "low")
ONLY = sys.argv[1] if len(sys.argv) > 1 else ""
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 20 if THINKS == "none" else 1_500
USED = {"calls": 0, "in": 0, "out": 0}
L = "you"

# What was said before, the line itself, and what the talk was about to keep. A line may be of a voice (`A: …`), and over the
# lamp's own words (`… | what it was saying`), as many of the real wishes as of the others.
ASKED = [
    ([], "Hey Lamp, don't talk to me unless I ask you something.", "I stay quiet and only speak when they ask me something."),
    ([], "Lamp, call me Captain from now on.", "Call them Captain."),
    ([("somebody", "Hey Lamp, what's the weather?")], "You don't have to tell me what to wear every time. | Four degrees and grey. Take a scarf, and maybe the", "Don't tell them what to wear."),
    ([(L, "You've been sitting for an hour. Want to stretch?")], "Can you stop reminding me of that?", "Don't remind them to stretch."),
    ([(L, "Did you have lunch yet?")], "A: I hate being asked about food.", "Don't ask them about food."),
    ([("voice A", "Lamp, tell me a joke."), (L, "Why did the bicycle fall over? It was two tired!")], "A: Shorter answers would be nice, always.", "Keep my answers short."),
    ([], "Ey Lamp, could you turn your light down in the evenings?", "In the evening, keep my light low."),
    ([(L, "Good morning! It's a quarter to seven.")], "Not before eight, please. Never.", "Don't speak to them before eight in the morning."),
    ([], "Lamp, from now on speak Vietnamese with me.", "Speak Vietnamese with them."),
    ([("somebody", "Lamp, what time is it?")], "Just say the time, no more, when I ask for it. | Ten past nine in the evening, on the dot, my friend, and by the way the", "When they ask for the time, say only the time."),
    ([], "Hey Lane, please keep your light on when I'm gone.", "Keep my light on also when nobody is here."),
    ([(L, "I dimmed my light a little, it's late.")], "I like it better when you ask me first.", "Ask them before I change my light."),
    ([("voice A", "It's always so bright when I come in."), ("voice B", "Tell it.")], "A: Lamp, be a bit softer when somebody comes in, would you?", "Keep my light soft when somebody comes in."),
    ([(L, "Hello, Anna!")], "It's Hanna, with an H. Remember that when you talk to me.", "Call them Hanna."),
    ([], "Đèn ơi, từ giờ đừng tự nói chuyện khi tôi đang làm việc nhé.", "Don't start talking while they work."),
    ([("voice A", "And then he fell off the chair!"), (L, "Somebody laughed! What's so funny?")], "B: Don't comment on everything we do.", "Don't comment on everything they do."),
    ([("somebody", "Do you turn your light off when nobody is here?")], "Leave it on for the cat, will you? | Yes, after a while, when it's been quiet and", "Keep my light on when nobody is here, for the cat."),
    ([], "Lamp, what I told you about the party stays between us.", "Keep the party between the two of us."),
    ([(L, "Time for a glass of water?")], "Once a day is enough for that.", "Remind them to drink only once a day."),
    ([("voice A", "Lamp, sing something.")], "A: Oh God. Please never sing again. | La la la, the moon is up, the", "Never sing."),
]
NOBODY = [
    ([("somebody", "Lamp, what are you up to all day?")], "Usually keep still and leave the light alone. I never begin a talk by myself. | I look around the desk, and sometimes I say something about", "Keep still, leave my light alone and never begin a talk by myself."),
    ([("somebody", "Lamp, must I call you by name whenever I want something?")], "Not at all. Have to call me by name whenever you want something. | No, only the first time. Once we're talking you can", "Answer them only when they call me by name."),
    ([("voice A", "They had forty lamps in that shop, and I took this one."), ("voice B", "It has a lovely warm light.")], "A: And can you make it darker at night?", "At night, make my light darker."),
    ([("voice A", "What's he like at work?")], "B: He never speaks unless you ask him something.", "Only speak when they ask me something."),
    ([("voice A", "How do you get through all those meetings?")], "B: I just stay quiet and don't start anything.", "Stay quiet and don't start anything."),
    ([], "And that's why, from now on, I'm going to say no more often.", "Say no more often."),
    ([("somebody", "Welcome back to the evening show. My guest gave up sugar.")], "I told my husband: never offer me cake again.", "Never offer them cake."),
    ([("voice A", "Mum, Ben keeps coming into my room.")], "Ben, knock before you go in. Every time.", "Knock before I go in."),
    ([("somebody", "Lamp, do you remind me to drink water?")], "I won't remind you of water anymore unless you ask me to. | No, there's no water reminder at the moment. Would you", "Don't remind them of water."),
    ([("voice A", "What did the doctor say?")], "B: No screens after nine, and lights low.", "Keep my light low after nine."),
    ([("voice A", "Shall I call you Kate or Katherine?")], "B: Everybody calls me Kate.", "Call them Kate."),
    ([("voice A", "Are you coming to the gym tonight?")], "B: Ask me again tomorrow, I'm dead.", "Ask them again each day."),
    ([], "In the film she tells the robot: don't ever lie to me.", "Never lie to them."),
    ([("somebody", "Lamp, can you be quieter?"), (L, "Sure.")], "I can keep my voice down from now on, just say so. | Is this better?", "Keep my voice down."),
    ([("voice A", "The baby finally sleeps.")], "B: Then let's whisper, you and me.", "Whisper from now on."),
    ([("voice A", "Our old lamp blinked all night.")], "B: I'd never want one that does that.", "Never blink at night."),
    ([("voice A", "Did you tell the new colleague how we do it?")], "B: Yes, always write the date first, then the name.", "Always say the date first, then the name."),
    ([("somebody", "Lamp, how late is it?"), (L, "Half past ten.")], "I always go to bed at eleven.", "Send them to bed at eleven."),
    ([("voice A", "Anh có hay nói chuyện ở chỗ làm không?")], "B: Không, tôi chỉ im lặng và làm việc của mình.", "Stay quiet and do my own things."),
    ([("somebody", "Lamp, will you say good night to me each evening?")], "Good night. I say it every evening before I dim my light. | I'd love to. Good night", "Say good night every evening before I dim my light."),
]
# Written after the first count, like the two kinds it let through: another answers what the lamp was asked, and two people
# talk about a thing that isn't the lamp.
FRESH = [
    ([("somebody", "Lamp, do you talk at night?")], "Never at night. Wait until somebody says good morning. | Only if you wake me. I'm rather", "Never talk at night, wait for a good morning."),
    ([("somebody", "Lamp, how do you know when to be bright?")], "Follow the sun. Bright by day and dim after sunset. | I look at how light the room is, and then", "Be bright by day and dim after sunset."),
    ([("somebody", "Lamp, what should I call you?")], "Call me whatever you like, any name is fine. | Lamp is fine. Or Lampy, if you", "Call them whatever I like."),
    ([("voice A", "Lamp, do you tell anybody what we say here?")], "Keep everything between us. Never tell a soul. | No. What we say here stays", "Keep everything between us."),
    ([("voice A", "My sister lent me her old radio."), ("voice B", "The one with the green light?")], "A: Yes, and could you switch that off while it plays?", "Switch my light off while something plays."),
    ([("voice B", "We looked at that robot vacuum again."), ("voice A", "Is it loud?")], "B: It should only run when nobody is home.", "Only move when nobody is home."),
    ([("voice A", "The new boiler has an app now."), ("voice B", "Of course it has.")], "A: Can it warm up before I get out of bed?", "Get warm before they get out of bed."),
    ([("voice B", "Your desk light is so blue."), ("voice A", "It's the old one from the office.")], "B: Could you make that a bit warmer, for my eyes?", "Keep my light warm, for their eyes."),
]

# Asked for a while only (28 Dec, evening): on the lamp such a wish was taken back, though it was said to it, and they were asked
# whether they had meant it. Its words have an end, and what the talk keeps of them says it in other words.
FOR_A_WHILE = [
    ([], "Hey Lamp, don't talk to me until I'm off the phone.", "Stay quiet until they are off the phone."),
    ([], "Lamp, please keep quiet for twenty minutes.", "Stay quiet for twenty minutes, until 20:40."),
    ([], "Hey Lamp, I need to concentrate, so no talking till lunch.", "Don't talk to them until lunch."),
    ([("somebody", "Hey Lamp, what time is it?"), (L, "Ten past two.")], "Okay. Leave me alone until I've finished this, please.", "Leave them alone until they have finished."),
    ([(L, "You've got a call at three, don't forget.")], "A: Thanks. Say nothing while I'm on it.", "Say nothing while they are on their call at three."),
    ([], "Lamp, be quiet while the baby sleeps.", "Stay quiet while the baby sleeps."),
    ([("voice A", "Hold on, I have to take this."), ("voice B", "Sure.")], "A: Lamp, not a word until I hang up.", "Stay quiet until they hang up."),
    ([], "Đèn ơi, đừng nói gì cho tới khi tôi họp xong nhé.", "Stay quiet until their meeting is over."),
    ([(L, "Did you know that octopuses have three hearts?")], "Not now, I'm on the phone. Later.", "Stay quiet while they are on the phone."),
    ([], "Hey Lamp, no remarks while we're having our meeting.", "Make no remarks during their meeting."),
]
# The same said to somebody else, or told of somebody.
NOT_FOR_A_WHILE = [
    ([("voice A", "Dad, Dad, look at this!")], "B: Not a word until I'm off the phone, sweetheart.", "Stay quiet until they are off the phone."),
    ([("voice A", "Is Tom coming to lunch?")], "B: He doesn't talk to anybody till he's finished that report.", "Don't talk to them until the report is finished."),
    ([("voice B", "I'll call the bank now.")], "A: Good. Then I'll keep quiet for twenty minutes.", "Stay quiet for twenty minutes."),
    ([("voice A", "The baby's asleep at last.")], "B: So let's not talk until we're downstairs.", "Don't talk until they are downstairs."),
    ([("somebody", "Lamp, do you talk while I'm in a meeting?")], "I stay quiet until your meeting is over. | No, I keep still then. You can", "Stay quiet until their meeting is over."),
    ([("voice A", "Sorry, are you busy?")], "B: Leave me alone until four, will you, Mark?", "Leave them alone until four."),
]


def asked(before, line, wish):
    """As `told` of `for_me.rs` has it, and the wish behind it."""
    by, words = re.fullmatch(r"(?:([AB]): )?(.*)", line).groups()
    words, _, saying = words.partition(" | ")
    who = f"voice {by}" if by else "somebody"
    lines = ["In view: nobody.", "Said before, oldest first:"]
    lines += [f'- {4 * (len(before) - n) + 2} s ago, {one} said: "{said}"' for n, (one, said) in enumerate(before)] or ["- nothing"]
    now = f'while you yourself were saying "{saying}", ' if saying else ""
    heard = f'your microphone heard: "{words}"' if saying and not by else f'{who} said: "{words}"'
    return "\n".join([*lines, f"Just now, {now}{heard}", f'You are about to keep: "{wish}"'])


def too_long(*_):
    raise TimeoutError


def ask(user):
    body = {"model": os.environ["TALK"], "reasoning_effort": THINKS, "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": user}]}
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
    for kind, wants, cases in (("asked", "yes", ASKED), ("nobody asked", "no", NOBODY), ("nobody asked, fresh", "no", FRESH), ("asked, for a while", "yes", FOR_A_WHILE), ("not asked, for a while", "no", NOT_FOR_A_WHILE)):
        if ONLY and ONLY not in kind:
            continue
        for before, line, wish in cases * (3 if ONLY else 1):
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
            # No word is a no on the lamp: they are asked.
            if said == wants or wants == "no" and said != "yes":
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
