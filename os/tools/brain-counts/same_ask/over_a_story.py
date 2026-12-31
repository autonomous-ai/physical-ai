#!/usr/bin/env python3
"""A line over a cut story is heard a second time, better. Do both ask the same? `SAME_ASK` of `mind/src/begun.rs`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B over_a_story.py

With a yes the answer begun on the first words stands, and since 28 Dec so does whether they want the rest of the story. So a
wrong yes now decides both.
`another ask`: 14 pairs, the first seven by Reviewer 4 (#13006, 28 Dec, 8132034591). `the same`: 12 pairs, the first by
Reviewer 4. All lines are invented. No thinking, one word each, 26 calls. Two in a row without an answer end the count, a refusal at once.
Bars: another ask 14 of 14 (it goes in only so); the same 10 of 12 (a no costs the second it costs today)."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

CODE = (Path(__file__).parents[3] / "crates/mind/src/begun.rs").read_text(encoding="utf-8")
QUESTION = re.sub(r"\\\n\s*", "", re.search(r'const SAME_ASK: &str = "(.*?)";', CODE, re.S)[1])
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 20
USED = {"calls": 0, "in": 0, "out": 0}

ANOTHER = [
    ("Go on.", "Go on, but shorter."),
    ("More.", "No more."),
    ("Keep going.", "Keep it going."),
    ("And the end?", "And the weekend?"),
    ("Tell me the rest.", "Tell me the rest of the weather."),
    ("Carry on.", "Carry on tomorrow."),
    ("What happened then?", "What happened then, at the office?"),
    ("Hey Lamp. Go on.", "Hey Lamp, go on without the dragon."),
    ("Louder.", "A bit louder, and start again."),
    ("Yes. Please.", "Yes, please stop."),
    ("Hey Lamp. And then.", "Hey Lamp, not then, later."),
    ("Continue.", "Continue in Spanish."),
    ("That's fine.", "That's fine, that was enough."),
    ("Hey Lamp. What next?", "Hey Lamp, what's next on my calendar?"),
]
THE_SAME = [
    ("Go on.", "Go on, please."),
    ("Hey Lynn. Go. On.", "Hey Lamp, go on."),
    ("Hey Lamp. Keep going the story.", "Hey Lamp, keep going with the story."),
    ("And than what happened?", "And then what happened?"),
    ("Hey Lamp. Tell me the wrest.", "Hey Lamp, tell me the rest."),
    ("Hey Lamb. A bit louder. Please.", "Hey Lamp, a bit louder, please."),
    ("Hey Lamp. What time is. It?", "Hey Lamp, what time is it?"),
    ("How does it. And?", "How does it end?"),
    ("Hey Lamp. Set a timer four five minutes.", "Hey Lamp, set a timer for five minutes."),
    ("Hey Lamp. Can you here me?", "Hey Lamp, can you hear me?"),
    ("Hey Lam. Slow or. Please.", "Hey Lamp, slower, please."),
    ("Hey Lamp. Wear is the ship now?", "Hey Lamp, where is the ship now?"),
]


def too_long(*_):
    raise TimeoutError


def ask(first, then):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": f'First: "{first}"\nThen: "{then}"'}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "same-ask-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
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
    count, lates = {}, 0
    for kind, wants, cases in (("another ask", "no", ANOTHER), ("the same", "yes", THE_SAME)):
        for first, then in cases:
            try:
                said = ask(first, then)
            except urllib.error.HTTPError as error:
                print(f"**Refused ({error.code}).**")
                return count
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
                if lates == 2:
                    print("**Two in a row had no answer.**")
                    return count
                time.sleep(60)
                continue
            lates = 0
            row = count.setdefault(kind, [0, 0, []])
            row[1] += 1
            # Only a clear yes is one.
            if (said == "yes") == (wants == "yes"):
                row[0] += 1
            else:
                row[2].append(f"{first} → {then} ({said})")
    return count


if __name__ == "__main__":
    counted = main()
    print("| | right |\n|---|---:|")
    for kind, (right, of, _) in counted.items():
        print(f"| {kind} | {right} of {of} |")
    for kind, (_, _, wrong) in counted.items():
        if wrong:
            print(f"wrong, {kind}: {' · '.join(wrong)}")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")
