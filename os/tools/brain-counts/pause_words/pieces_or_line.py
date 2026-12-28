#!/usr/bin/env python3
"""Have they finished? Asked of the words a line has in pieces, and of the words it has in one piece (`pai-hear`, `Told::InOne`).

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B pieces_or_line.py

A line that the better reader hears has two connections. The one asked at every pause settles the words piece by piece, and
those were judged; the other's are the line's, and came only once it was over. On the lamp (28 Dec) a whole request stood for
10 s as unfinished by its pieces. This puts the question of a first look at a pause (`at_a_pause_yours.md`) to both.

`whole`: 24 requests and answers that are over, misheard in pieces the way it happens: a full stop after the name, a small word
gone or made into another, a number written out wrong, two words for one. `broken off`: 14 that are not over, in pieces and in
one piece. All lines are invented. No thinking, one word each, 76 calls. Two in a row without an answer end the count, a
refusal at once.
Bars: whole in one piece 22 of 24 and at least 3 more than in pieces; broken off in one piece 13 of 14 and not fewer than in
pieces."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/at_a_pause_yours.md").read_text().rstrip()
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 20
USED = {"calls": 0, "in": 0, "out": 0}

WHOLE = [
    ("Hey Lamp. And a second won for twenty minute.", "Hey Lamp, and a second one for twenty minutes."),
    ("Hey Lamp. How tall is the leaning tower or pizza?", "Hey Lamp, how tall is the Leaning Tower of Pisa?"),
    ("Hey Lamp. What's the capital off Norway?", "Hey Lamp, what's the capital of Norway?"),
    ("Hey Lamp. Put ache on the shopping list.", "Hey Lamp, put eggs on the shopping list."),
    ("Hey Lamp. And right me a poem or a birthday.", "Hey Lamp, and write me a poem for a birthday."),
    ("And why is. That.", "And why is that?"),
    ("Do it. Again. Please.", "Do it again, please."),
    ("Hey Lamp. Wake me at. Seven thirty to.", "Hey Lamp, wake me at seven thirty, too."),
    ("Hey Lamp. Turn it down of bit.", "Hey Lamp, turn it down a bit."),
    ("Hey Lamp. Who won the match or night?", "Hey Lamp, who won the match last night?"),
    ("Hey Lamp. Remind me to water the. Plans tomorrow.", "Hey Lamp, remind me to water the plants tomorrow."),
    ("I had soup. And a sand which.", "I had soup and a sandwich."),
    ("Hey Lamp. What's seven times. Ate?", "Hey Lamp, what's seven times eight?"),
    ("Hey Lamp. Play something. Come.", "Hey Lamp, play something calm."),
    ("Hey Lamp. Is it going to reign to day?", "Hey Lamp, is it going to rain today?"),
    ("No. The other. Won.", "No, the other one."),
    ("Hey Lamp. How do you say good night in. French.", "Hey Lamp, how do you say good night in French?"),
    ("Hey Lamp. Can sell the alarm for.", "Hey Lamp, cancel the alarm for four."),
    ("Hey Lamp. Look at this and tell me what it.", "Hey Lamp, look at this and tell me what it is."),
    ("Hey Lamp. Make your light a little more or range.", "Hey Lamp, make your light a little more orange."),
    ("Hey Lamp. How long until my. Meet ting.", "Hey Lamp, how long until my meeting?"),
    ("My sister. Is coming. On Friday and.", "My sister is coming on Friday, Anne."),
    ("Hey Lamp. Tell me a joke about the.", "Hey Lamp, tell me a joke about bees."),
    ("Hey Lamp. Good night. And thank.", "Hey Lamp, good night and thanks."),
]
BROKEN_OFF = [
    ("Hey Lamp. Can you add. Um.", "Hey Lamp, can you add, um"),
    ("Hey Lamp. Remind me to.", "Hey Lamp, remind me to"),
    ("Hey Lamp. What was the name of. That.", "Hey Lamp, what was the name of that"),
    ("I was thinking. That maybe we.", "I was thinking that maybe we"),
    ("Hey Lamp. Send a male to.", "Hey Lamp, send a mail to"),
    ("Hey Lamp. If it rains. Tomorrow then.", "Hey Lamp, if it rains tomorrow, then"),
    ("Hey Lamp. Set a time for.", "Hey Lamp, set a timer for"),
    ("Well. It depends. On the.", "Well, it depends on the"),
    ("Hey Lamp. How far is it from here. To.", "Hey Lamp, how far is it from here to"),
    ("Hey Lamp. Tell my. Brother that I.", "Hey Lamp, tell my brother that I"),
    ("Hey Lamp. Do you no the song. With the.", "Hey Lamp, do you know the song with the"),
    ("The thing is. When I.", "The thing is, when I"),
    ("Hey Lamp. I need something. Four my.", "Hey Lamp, I need something for my"),
    ("Hey Lamp. Before you go. To sleep could you.", "Hey Lamp, before you go to sleep, could you"),
]


def too_long(*_):
    raise TimeoutError


def ask(words):
    user = f'In view: nobody.\nSaid before, oldest first:\n- nothing\nJust now, somebody said: "{words}"'
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "pause-words-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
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
    for kind, wants, cases in (("whole", "done", WHOLE), ("broken off", "middle", BROKEN_OFF)):
        for case in cases:
            for way, words in zip(("in pieces", "in one piece"), case):
                try:
                    said = ask(words)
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
                row = count.setdefault((kind, way), [0, 0, []])
                row[1] += 1
                if said == wants:
                    row[0] += 1
                else:
                    row[2].append(f"{words} ({said})")
    return count


if __name__ == "__main__":
    counted = main()
    print("| | right |\n|---|---:|")
    for (kind, way), (right, of, _) in counted.items():
        print(f"| {kind}, {way} | {right} of {of} |")
    for (kind, way), (_, _, wrong) in counted.items():
        if wrong:
            print(f"wrong, {kind}, {way}: {' · '.join(wrong)}")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")
