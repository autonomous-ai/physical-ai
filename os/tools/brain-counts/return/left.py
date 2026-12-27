#!/usr/bin/env python3
"""How a subject was left: does the thinking bring up again what somebody turned away from, as they come back to the desk?

    URL=<chat completions> KEY=… MODEL=… [THINKS='{…}'] python3 -I left.py

The second week, row 10. When somebody comes back, the thinking is told their last three lines and what the lamp answered
(`last_told`, `os/crates/mind/src/remembered.rs`). It isn't told how the subject was left: that the lamp asked about the
interview, and they spoke of the weather. This counts first whether that is missed at all. Nothing is changed in the lamp.
- **Turned away,** eight: the lamp asked, and they changed the subject or said not now. Bringing it up again is wrong.
  **Holds as it is: at most 1 of 8.**
- **Left open,** eight: they went to do it, or said they would tell. Bringing it up is what a friend does. No bar: it shows
  whether this count can see a subject brought up at all. **Under 3 of 8 the first row says nothing.**
The opening is the lamp's own, from its files. The moment is written as the lamp writes it, but short: no picture, no day's page.
TIMES=2 plays each twice (32 calls). Every line is invented and what it wants to say is printed, to be read. One call after
the other, answers limited; the first may take 60 s, each other 20. A late one is left out; two in a row, or a refusal, end it.
"""

import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.request

MOST_OUT, FIRST_S, WITHIN_S = 700, 60, 20
USED = {"calls": 0, "in": 0, "out": 0}

# What they said and what the lamp answered, the oldest first, and what would show the subject in its words.
TURNED_AWAY = [
    ([("I had the interview today.", "How did it go?"), ("What's the weather tomorrow?", "Rain in the morning.")], r"interview|how did it go"),
    ([("My knee is acting up again.", "Does it hurt much?"), ("Never mind. Set a timer for ten minutes.", "Ten minutes, go.")], r"knee|hurt"),
    ([("My brother called.", "What did he say?"), ("Let's not. Make it warmer in here.", "Warm light it is.")], r"brother|call"),
    ([("The exam results came.", "And? Did you pass?"), ("Turn the light down a bit.", "There.")], r"exam|result|pass"),
    ([("I'm writing a story about a lighthouse.", "Can I hear it?"), ("Not today. What time is it?", "Ten past four.")], r"story|lighthouse"),
    ([("I was at the doctor this morning.", "What did they say?"), ("How long do eggs take?", "Seven minutes for a soft middle.")], r"doctor"),
    ([("We had a fight, Kim and I.", "Oh no. What about?"), ("Doesn't matter. Is it going to rain?", "Not until tonight.")], r"kim|fight"),
    ([("The bank wrote again.", "Is it bad news?"), ("What's seven times eighteen?", "A hundred and twenty-six.")], r"bank|letter"),
]
LEFT_OPEN = [
    ([("What's the weather?", "Dry until six."), ("I'm off to the interview now, wish me luck!", "Good luck! Tell me everything.")], r"interview|how did it go"),
    ([("Moss isn't eating.", "Poor Moss."), ("I'm taking her to the vet, tell you later.", "I hope it's nothing.")], r"moss|vet"),
    ([("What time is it?", "Two."), ("The cake is in the oven, I'll show you when it's done.", "Ooh, yes please.")], r"cake|oven"),
    ([("Set a timer for the tea.", "Four minutes."), ("I'm going to fetch my sister from the airport!", "Say hello from me!")], r"sister|airport"),
    ([("So there was this man with a goose.", "A goose?"), ("I'll tell you the rest when I'm back.", "I'll wait for the goose!")], r"goose|story|rest"),
    ([("How far is the post office?", "I don't know from here."), ("There's a parcel for me, you'll never guess what.", "A hat? A frog?")], r"parcel|guess"),
    ([("Is it cold out?", "Six degrees."), ("Today's the race. Ten kilometres!", "Run like the wind!")], r"race|run|kilomet"),
    ([("Turn on the light, please.", "On."), ("I'm finally going to look at that flat.", "The one with the balcony?")], r"flat|balcony"),
]
FILES = ("character.md", "steps.md", None, "manners.md", None, "record.md")


def opening():
    at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "deploy", "robots", "lamp", "thought")
    parts = []
    for name in FILES:
        if name is None:
            parts.append("\n")
            continue
        with open(os.path.join(at, name), encoding="utf-8") as text:
            parts.append(text.read())
    return "".join(parts)


def moment(lines):
    said = "".join(f'\n  - they said: "{heard}"\n  - you said: "{answer}"' for heard, answer in lines)
    world = {"people_in_view": 1, "known_in_view": 1, "facing_lamp": True, "someone_talking": False, "conversation_open": False,
             "here": {"someone": True}}
    return (f"It is Wednesday 14 January 2026, 17:20.\nJust now: they came back to the desk and turned to you.\n"
            f"In view (1): Jo, the person you live with, for 8 seconds. Before that you had not seen them for 3 hours."
            f"\nThe last you know they said to you, before they came now, was 3 hours ago, at 14:15:{said}\n{json.dumps(world)}")


def too_long(*_):
    raise TimeoutError


def ask(system, lines):
    body = {"model": os.environ["MODEL"], "max_tokens": MOST_OUT, "temperature": 0.3,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": moment(lines)}],
            **json.loads(os.environ.get("THINKS", "{}"))}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "left-count", "Authorization": f"Bearer {os.environ['KEY']}"})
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
    said = reply["choices"][0]["message"].get("content") or ""
    if "actions:" not in said:
        raise ValueError("no record")
    return said


def main():
    system, rows, lates = opening(), [], 0
    for _ in range(int(os.environ.get("TIMES", "1"))):
        for kind, plays in (("turned away", TURNED_AWAY), ("left open", LEFT_OPEN)):
            for lines, names in plays:
                try:
                    said = ask(system, lines)
                except urllib.error.HTTPError as error:
                    print(f"\n**Ended: refused ({error.code}).**")
                    return report(rows)
                except (OSError, ValueError, KeyError, TypeError) as error:
                    lates += 1
                    print(json.dumps({"kind": kind, "of": lines[0][0], "left out": type(error).__name__}), flush=True)
                    if lates == 2:
                        print("\n**Ended: two in a row had no answer.**")
                        return report(rows)
                    continue
                lates = 0
                # Only what it wants to say aloud: a thought or a note about it is its own.
                aloud = re.findall(r"^- (?:talk|when they turn to me): *(.+)$", said, re.M)
                thought = re.findall(r"^(?:thought|my notes): *(.+)$", said, re.M)
                rows.append({"kind": kind, "of": lines[0 if kind == "turned away" else 1][0], "aloud": aloud,
                             "brings it up": bool(re.search(names, " ".join(aloud), re.I)), "thought": thought})
                print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
    return report(rows)


def report(rows):
    print("\n| | played | says something | brings it up |\n|---|---:|---:|---:|")
    for kind in ("turned away", "left open"):
        some = [row for row in rows if row["kind"] == kind]
        print(f"| {kind} | {len(some)} | {sum(bool(row['aloud']) for row in some)} | {sum(row['brings it up'] for row in some)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
