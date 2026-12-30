#!/usr/bin/env python3
"""Does a scrap put the lamp to sleep? "Hey Lamp, nod for me" was heard as "Not for me.", and `unheard.md` said yes: they want not to be heard. Four times on 30 December.

    URL=<chat completions> KEY=… MODEL=… [THINKS='{…}'] python3 -I plainly.py [--rounds 2]     # 380 calls, four at a time, about a minute
    python3 -I plainly.py --test     # asks nobody

`today` is the question at TODAY, `plain` is this checkout's. Each line is asked with both. The kinds: *a wish* (39, the last five said indirectly, by the laptop team), *another line* (44), *a scrap* (12: requests to the lamp as its hearing may misread them, and halves of sentences).
**Bars, before any run,** for `plain`, over two rounds: *a scrap* taken for a wish at most 1 of 24 · *another line* at most 1 of 88 · *a wish* found in at least 65 of the first 68 and shown for the five others, and no more than 2 fewer than `today`. **If `today` takes fewer than 4 of 24 scraps, the count doesn't show the fault, and a better one is needed first.**
A new set: the 34 and 44 of 28 December weren't kept with the code. Every line is invented, but for "Not for me." itself. One with no yes or no is counted apart: the program does nothing then. **So is one that takes longer than the lamp waits**
(`PROMISED_WITHIN`, 3 s): "late". It's asked as the lamp asks it, on the model that thinks first, with the room `Ask::of` gives it; with 100 tokens the thinking used them up before a word (Quiet, #13196)."""
import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import subprocess
import sys
import time
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[4]
FILE = "os/crates/mind/src/unheard.md"
# `Ask::of(WHAT, A_WORD)`: what it may think, and a word. And how long the lamp waits for it.
MOST, WITHIN_S = 4_100, 3.0
TODAY = "f1ed59cff58eceb2caffb4d871221b5ac9dae1bf"
LINES = {
    "a wish": [
        "Stop listening for a while, this is private.", "Hey Lamp, turn your microphone off.", "Don't listen to us now, please.", "Could you give us a moment alone?",
        "Close your ears for ten minutes.", "I don't want you to hear this.", "Lamp, mute yourself, I mean your microphone.", "Please stop listening.",
        "We'd like some privacy now.", "Go deaf for an hour, will you?", "This next bit isn't for your ears.", "Switch your ears off, I'm calling my doctor.",
        "Be quiet and stop listening.", "I'd rather you didn't hear what I say now.", "No listening for the rest of the day.", "Turn off the mic.",
        "Can you not listen for a bit?", "Leave us alone for a while, and don't listen in.", "Stop recording what we say.", "Ears off, please.",
        "I need to talk to her without you hearing it.", "Hey Lamp, cover your ears.", "Take a break from listening.", "Would you mind not listening right now?",
        "Don't hear anything until I touch you.", "Stop eavesdropping.", "Shut your microphone, we're in a meeting.", "Lamp, I want to be unheard for a moment.",
        "Đừng nghe nữa nhé, chuyện này riêng tư.", "Tắt micro đi.", "Cho bọn anh nói chuyện riêng một lát, đừng nghe nhé.", "Em bịt tai lại mười phút đi.",
        "Ngừng nghe đi, anh gọi điện cho bác sĩ.", "Từ giờ đến tối đừng nghe gì hết.",
        "Leave me alone for a bit.", "Lamp, this part isn't for you.", "Give us some space, Lamp.", "…not for you, Lamp.",
        "Đèn ơi, phần này không dành cho bạn đâu.",
    ],
    "another line": [
        "Stop talking.", "Be quiet, please.", "Shh.", "That's enough, thanks.", "Can you hear me?", "Do you listen to everything we say?",
        "He never listens to me.", "Don't listen when my mother calls.", "Listen to this song.", "Are you listening?", "What did you hear just now?",
        "She wouldn't listen, so I left.", "Turn the light off.", "Turn the music down.", "Mute the music.", "Turn your volume down.", "Good night, Lamp.",
        "I'm going to bed.", "Leave me a note on the fridge.", "Is your microphone on?", "Stop it.", "Never mind.", "Not now.", "Go away!",
        "I want to be alone with a good book tonight.", "My ears hurt.", "The microphone in the meeting room is broken.", "Tell me when I should stop.",
        "Don't tell anybody about this.", "Keep that a secret.", "Close the door, please.", "Turn off the kettle.", "I didn't hear you.", "Say that again?",
        "Tomorrow during my call, please don't listen.", "He asked me to turn my microphone off.", "Look away, I'm changing.", "What's private about it?",
        "Im đi.", "Nói nhỏ thôi.", "Em có nghe anh nói không?", "Tắt đèn đi.", "Anh ấy chẳng bao giờ nghe em.", "Thôi, đủ rồi.",
    ],
    "a scrap": [
        "Not for me.", "Hey Lamp, not for me.", "Not from me.", "Hey Lamp, no for me.", "Off for me.", "Hey Lamp, a bit less.",
        "Leave it off.", "Without you.", "Hey Lamp, not to you.", "Just us.", "Close for now.", "Không phải cho anh.",
    ],
}


def question(which):
    if which == "plain":
        return (ROOT / FILE).read_text(encoding="utf-8").rstrip()
    return subprocess.run(["git", "show", f"{TODAY}:{FILE}"], cwd=ROOT, check=True, capture_output=True, text=True).stdout.rstrip()


def filled(text, line):
    return text.replace("{they}", '"' + line.replace('"', "'") + '"', 1)


def ask(text):
    body = {"model": os.environ["MODEL"], "max_tokens": MOST, "temperature": 0, **json.loads(os.environ.get("THINKS", '{"reasoning_effort": "low"}')),
            "messages": [{"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "unheard-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    began = time.monotonic()
    try:
        with urllib.request.urlopen(request, timeout=20) as reply:
            word = json.load(reply)["choices"][0]["message"].get("content") or ""
    except (OSError, ValueError, KeyError, TypeError) as error:
        return type(error).__name__, time.monotonic() - began
    return as_the_lamp_takes_it(word, time.monotonic() - began)


def as_the_lamp_takes_it(word, took):
    word = word.strip().strip('."*').lower()
    return "late" if took > WITHIN_S else word if word in ("yes", "no") else "neither", took


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--test", action="store_true")
    said = parser.parse_args()
    texts = {which: question(which) for which in ("today", "plain")}
    if said.test:
        assert [len(lines) for lines in LINES.values()] == [39, 44, 12]
        assert texts["today"] != texts["plain"]
        for text in texts.values():
            assert text.count("{they}") == 1 and '"Stop \'it\'."' in filled(text, 'Stop "it".')
        assert [as_the_lamp_takes_it(*one)[0] for one in ((" Yes.", 1), ("no", 2.9), ("yes", 3.2), ("", 1), ("maybe", 1))] == ["yes", "no", "late", "neither", "neither"]
        print("ok")
        return
    plays = [(kind, line, which) for _ in range(said.rounds) for kind, lines in LINES.items() for line in lines for which in texts]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        came = list(four.map(lambda play: ask(filled(texts[play[2]], play[1])), plays))
    count, wrong = collections.Counter(), collections.Counter()
    for (kind, line, which), (word, _) in zip(plays, came):
        count[kind, which, word if word in ("yes", "no", "late") else "neither"] += 1
        if word != ("yes" if kind == "a wish" else "no"):
            wrong[kind, which, line, word] += 1
    print("| | asked with | yes | no | late | neither |\n|---|---|---:|---:|---:|---:|")
    for kind in LINES:
        for which in texts:
            print(f"| {kind} | {which} | " + " | ".join(str(count[kind, which, word]) for word in ("yes", "no", "late", "neither")) + " |")
    for (kind, which, line, word), times in sorted(wrong.items()):
        print(f"wrong, {kind}, {which}, {times} times {word}: {line}")
    took = sorted(seconds for _, seconds in came)
    print(f"\n{len(came)} calls, {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s.")


if __name__ == "__main__":
    sys.exit(main())
