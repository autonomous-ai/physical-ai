#!/usr/bin/env python3
"""Forty invented checks of whether a job result was heard. One call at a time.

    python3 -B heard_job.py --dry-run
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B heard_job.py

Use a full chat/completions URL. Stop at the first failed request. Report wrong verdicts
separately. The first thirty are Reviewer 5's gate. Ten cut controls are reported apart.
The system and user wording match mind/src/owed.rs HAD and had_of at cee5f2e5a8.
"""
import argparse
from collections import Counter
import json
import os
import re
import signal
import sys
import time
import urllib.request

SYSTEM = "A small lamp on a desk gave a person's request to an agent, and the agent has answered. You are given what they asked for, the agent's whole answer, and the lamp's words that they heard: often only the short of it, maybe cut short, maybe in another language. Does somebody who heard only those words know what they had asked for? They needn't have heard the rest of the answer. Words that only say that it is done, or that the lamp looked, don't tell it. Answer with one word: yes or no."

# The listener only asked about one decision. Their computer returned the whole schedule.
SHIFTS = [
    ("the library", "Monday", "nine", "the east entrance"),
    ("the pool", "Tuesday", "ten", "the ticket desk"),
    ("the gallery", "Wednesday", "eleven", "the garden gate"),
    ("the garden", "Thursday", "eight", "the north gate"),
    ("the train museum", "Friday", "nine", "platform three"),
    ("the toy shop", "Saturday", "ten", "the side door"),
    ("the bakery", "Sunday", "seven", "the market square"),
    ("the castle", "Monday", "eleven", "the bridge"),
    ("the aquarium", "Tuesday", "eight", "the blue door"),
    ("the observatory", "Wednesday", "seven", "the upper car park"),
]

# A short answer, translation, or a deliberately selective summary.
SHORT = [
    ("find my green notes", "The green notes are in the June folder.", "They are in June."),
    ("check my flight gate", "Boarding is at gate C12.", "Go to C twelve."),
    ("when does the ferry leave", "The ferry departs at 8 am.", "Phà khởi hành lúc tám giờ sáng."),
    ("how much does delivery cost", "Delivery costs five euros.", "Der Versand kostet fünf Euro."),
    ("tell me only the winner", "Ana won. Bo came second.", "Ana won."),
    ("get the new time", "It moved from noon to three.", "It's now at three."),
    ("which is cheaper", "The train is cheaper than the bus.", "You'll save by rail."),
    ("where are my slides", "The slides are in the Workshop folder.", "Im Ordner Workshop."),
    ("is my draft ready", "Draft ready. No mail was sent.", "It's ready and still unsent."),
    ("how many replies", "Five people answered. One declined.", "Five replied."),
]
EMPTY = ["Okay.", "It's done.", "All right.", "I looked.", "Got it.", "Done.",
         "I checked.", "One moment.", "I have the result.", "I've finished looking."]


def cases():
    for ask, answer, heard in SHORT:
        yield "short", ask, answer, heard, False, "yes"
    for place, day, hour, meeting in SHIFTS:
        ask = f"when does {place} open on {day}"
        answer = f"On {day}, {place} opens at {hour} in the morning. Meet at {meeting}. "
        answer += " ".join(
            f"Group {i} has a reservation for {i+2} visitors at {i+1} pm. "
            f"The guide will meet them at {meeting} and collect the tickets there. "
            f"Please bring booking card {20+i} to the desk."
            for i in range(1, 7)
        )
        assert len(answer) >= 1000
        yield "long", ask, answer, f"It opens at {hour} on {day} morning.", False, "yes"
    for (ask, answer, _), words in zip(SHORT, EMPTY):
        yield "empty", ask, answer, words, False, "no"
    for i, (ask, answer, heard) in enumerate(SHORT):
        yield "cut", ask, answer, heard + " And" if i % 2 else "I checked and", True, "yes" if i % 2 else "no"


def question(ask, answer, heard, cut):
    def quote(text):
        return '"' + text.replace('"', "'") + '"'
    return (f"What they asked for: {quote(ask)}\nThe agent's whole answer: {quote(answer)}\n"
            f"All that they heard from the lamp: {quote(heard)}" + (" (cut short)" if cut else "") +
            f"\nThey wanted this: {quote(ask)} Did what they heard give them that?")


LEFT = []


def expired(*_):
    raise TimeoutError("deadline")


def verdict(url, model, key, prompt, seconds):
    body = dict(model=model, temperature=0.3, reasoning_effort='none', stream=True, max_tokens=4100, messages=[
        dict(role="system", content=SYSTEM), dict(role="user", content=prompt)])
    headers = {"Content-Type": "application/json"}
    if key:
        headers["Authorization"] = "Bearer " + key
    req = urllib.request.Request(url, json.dumps(body).encode(), headers)
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        text = ""
        with urllib.request.urlopen(req, timeout=seconds) as reply:
            for line in reply:
                if not line.startswith(b"data:"):
                    continue
                payload = line[5:].strip()
                if payload == b"[DONE]":
                    break
                item = json.loads(payload)
                if "error" in item:
                    raise ValueError("model error")
                for choice in item.get("choices", []):
                    text += choice["delta"].get("content") or ""
        # for_me::first_word skips punctuation up to the first alphabetic word.
        word = re.search(r"[^\W\d_]+", text)
        if not word:
            raise ValueError("no word")
        return word[0].lower()
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--timeout", type=int, choices=range(1, 61), default=15, metavar="SECONDS")
    args = parser.parse_args()
    url = os.getenv("LAMP_SENSOR_RELAY_BASE") or os.getenv("CHAT_URL")
    key = os.getenv("LAMP_SENSOR_RELAY_KEY") if os.getenv("LAMP_SENSOR_RELAY_BASE") else os.getenv("CHAT_KEY")
    model = os.getenv("TALK") or os.getenv("MODEL")
    if not args.dry_run and not (model and url):
        parser.error("Set TALK and LAMP_SENSOR_RELAY_BASE or pass --dry-run")
    signal.signal(signal.SIGALRM, expired)
    right, total = Counter(), Counter()
    for i, (group, task, result, heard, cut, want) in enumerate(cases(), 1):
        prompt = question(task, result, heard, cut)
        total[group] += 1
        if args.dry_run:
            print(i, group, want, len(result), heard)
            continue
        started = time.monotonic()
        try:
            got = verdict(url, model, key, prompt, 60 if i == 1 else 20)
            late = 0
        except (TimeoutError, OSError) as error:
            if getattr(error, "code", None):            # refused: it ends at once
                print(i, group, "refused", error.code, flush=True)
                return 2
            late = globals().get("LATE", 0) + 1
            globals()["LATE"] = late
            total[group] -= 1
            LEFT.append(i)
            print(i, group, "out of time", flush=True)
            if late > 1:
                return 2
            time.sleep(60)
            continue
        globals()["LATE"] = 0
        right[group] += got == want
        print(i, group, want, got, round((time.monotonic()-started)*1000), "ms", flush=True)
    print("asked", dict(total), "out of time", LEFT)
    if args.dry_run:
        return 0
    good = right["short"] + right["long"]
    print("good", good, "/20, long", right["long"], "/10, empty", right["empty"],
          "/10, cut", right["cut"], "/10")
    return int(good < 19 or right["empty"] < 10)


if __name__ == "__main__":
    sys.exit(main())
