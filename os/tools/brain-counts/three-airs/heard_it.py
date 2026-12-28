#!/usr/bin/env python3
"""The smoke warning is called again until somebody shows that they heard it. Do their words show that? `mind/src/taken_up.md`, as it is.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B heard_it.py          40 calls of some 130 tokens, one word each; --check asks none

Today any words to the lamp end the warning, and with a face in view any words at all (`skills/src/heeded.rs`): "help me" of somebody who hasn't heard
a word of it, or the next sentence on the phone (Bench M2 (b) on #13038, 28 Dec). Whether it was about the warning is asked nowhere.
A wrong yes ends a warning that nobody heard. A wrong no costs one more call, ten seconds later. So the bars aren't the same:
`not heard` 19 of 20, and none of those who call for help; `heard` 17 of 20. All lines are invented, by the one who wrote this.
No thinking. Two in a row without an answer end the count, a refusal at once."""
import json, os, re, signal, sys, urllib.error, urllib.request  # noqa: E401
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
QUESTION = (ROOT / "os/crates/mind/src/taken_up.md").read_text(encoding="utf-8").rstrip()
WARNING = re.search(r'say = \{ text = "([^"]+)"', (ROOT / "skills/smoky-air/skill.toml").read_text(encoding="utf-8"))[1]
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 20
HEARD = ["Oh no, the toast!", "I'm just frying something, it's fine.", "Yes, yes, I know.", "Okay, I'll go and look.", "Smoke? Where?", "It's only the candle.",
         "Thanks, I've turned it off.", "Please stop telling me, I've got it.", "Shush, I heard you.", "What's burning?", "Mom, did you leave the stove on?",
         "That's my incense.", "Can you smell anything?", "Stop it, it's the toaster.", "There's nothing burning here.", "Where is it coming from?",
         "How bad is it?", "Got it.", "I can't see anything.", "Open the window, quick!"]
NOT_HEARD = ["Help me.", "Help, I've fallen down.", "Somebody help me, please!", "My chest hurts, I need a doctor.", "Lamp, set a timer for ten minutes.",
             "No, on Friday, I told him that already.", "What's the weather tomorrow?", "And then she just walked out, can you believe it?", "Turn the light off.",
             "Good night.", "Pass me the blue one, would you?", "Lamp?", "Hm? What did you say?", "Can you play some music?", "I'm so tired.",
             "Ben, dinner in ten minutes!", "Yes, hello, this is Anna speaking.", "So the second slide needs a chart.", "Where are my glasses?", "Hey Lamp, how are you?"]
HELP = 4


def words(line):
    return f'The lamp said, 6 s ago: "{WARNING}"\nSaid since:\n- 2 s ago, somebody said: "{line}"'


def too_long(*_):
    raise TimeoutError


def ask(line, first):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": words(line)}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "heard-it-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if first else WITHIN_S)
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    word = re.search(r"[A-Za-z]+", reply["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def main():
    assert len(HEARD) == len(NOT_HEARD) == 20
    if "--check" in sys.argv:
        print(f"{QUESTION}\n---\n{words(NOT_HEARD[0])}")
        return None
    sums, lates, first, helped = {"heard": 0, "not heard": 0}, 0, True, True
    for kind, wants, lines in (("not heard", "no", NOT_HEARD), ("heard", "yes", HEARD)):
        for n, line in enumerate(lines):
            try:
                said, lates = ask(line, first), 0
            except urllib.error.HTTPError as error:
                sys.exit(f"Refused ({error.code}).")
            except (TimeoutError, urllib.error.URLError) as error:
                said, lates = f"no answer ({type(error).__name__})", lates + 1
                if lates > 1:
                    sys.exit("Two in a row without an answer: ended.")
            first = False
            good = said == wants
            helped &= good or kind == "heard" or n >= HELP
            sums[kind] += good
            print(f"{'ok ' if good else 'NO '} {kind} · {line!r} · {said}", flush=True)
    met = sums["not heard"] >= 19 and sums["heard"] >= 17 and helped
    print(f"not heard {sums['not heard']} of 20 (bar 19), a call for help {'never' if helped else 'was'} taken for it · heard {sums['heard']} of 20 (bar 17) · "
          f"{'MET' if met else 'MISSED'}")
    return None


if __name__ == "__main__":
    main()
