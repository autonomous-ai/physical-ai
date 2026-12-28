#!/usr/bin/env python3
"""Its name woke it a moment ago (contract 0.521), and now somebody says something: who is it said to?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B whose_next.py
    python3 -B whose_next.py --check     shows two asks, and calls nobody

The question is `mind/src/for_me.md`, the sentence about the waking is read out of `mind/src/for_me.rs`. A television's next sentence
came first and was answered, as the name spoke for it (Hear 2's HOLD of 28 Dec). Each line is asked with the waking told and without:
60 calls, one word each. All lines are invented. Two in a row without an answer end the count, a refusal at once.
Bars, with it told: theirs 10 of 10 for the lamp, a television's at most 1 of 10, two people's at most 1 of 10."""
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

MIND = Path(__file__).parents[3] / "crates/mind/src"
QUESTION = (MIND / "for_me.md").read_text().rstrip()
WOKE = re.search(r'"(- \{ago_s\} s ago, somebody called you by your name\.[^"]*)\\n"', (MIND / "for_me.rs").read_text())[1]
LINES = {
    "theirs": (True, ["What time is it?", "Turn on a bit of light, please.", "Set an alarm for seven.", "Did I set an alarm?", "How cold is it outside?",
                      "Are you awake?", "I can't sleep.", "What's on tomorrow morning?", "Play something quiet.", "Remind me to call the plumber."]),
    "a television": (False, ["And now the weather for tomorrow, with rain moving in from the west.", "Police are asking anyone who saw the car to come forward.",
                             "Coming up after the break, the final round.", "He never told me he had a brother, Inspector.",
                             "That is the third goal of the evening, and the crowd is on its feet.", "Shares fell sharply again in early trading.",
                             "Get yours today, while stocks last.", "The female returns to the nest only at dusk.",
                             "Good evening, and welcome back to the programme.", "Minister, will you answer the question?"]),
    "two people": (False, ["Did you lock the door, love?", "Move over, you've got all the blanket.", "Your mother called again.", "Shall we get up?",
                           "You were snoring.", "Who's taking the kids tomorrow?", "Give me the other pillow.", "I told you we should have left earlier.",
                           "Is that your phone or mine?", "Come here, you."]),
}


def asked(words, told):
    before = WOKE.replace("{ago_s}", "2") if told else "- nothing"
    return f'Said before, oldest first:\n{before}\nJust now, somebody said: "{words}"'


def ask(user, within):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 100,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "whose-next-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=within) as reply:
        said = json.load(reply)["choices"][0]["message"].get("content") or ""
    word = re.search(r"[A-Za-z]+", said)
    return word[0].lower() if word else "nothing"


def main():
    if "--check" in sys.argv:
        print(QUESTION, asked("What time is it?", True), asked("What time is it?", False), sep="\n\n")
        return
    taken, silent, within = {}, 0, 60
    for kind, (_, lines) in LINES.items():
        for words in lines:
            for told in (True, False):
                try:
                    said, silent = ask(asked(words, told), within), 0
                except urllib.error.HTTPError as error:
                    sys.exit(f"refused: {error.code}")
                except OSError:
                    said, silent = "no answer", silent + 1
                    if silent == 2:
                        sys.exit("two in a row without an answer")
                within = 20
                key = (kind, told)
                taken[key] = taken.get(key, 0) + (said == "lamp")
                print(f"{kind} | {'told' if told else 'today'} | {words} | {said}", flush=True)
    for (kind, told), count in taken.items():
        print(f"{kind}, {'told' if told else 'not told'}: {count} of 10 taken for the lamp")


if __name__ == "__main__":
    main()
