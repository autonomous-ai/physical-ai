#!/usr/bin/env python3
"""The smoke warning is called again until somebody shows that they heard it. Do their words show that? `mind/src/heard_a_warning.md`, as it is.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B heard_a_warning.py      52 calls of some 220 tokens, one word each; --check asks none

The lines and the bars are Stage's, word for word (heard_it.py at b5b0335336), who puts another question to them: did anybody answer?
A wrong yes ends a warning that nobody heard, a wrong no costs one more call. So `not heard` 19 of 20 and `heard` 17 of 20, once each. The four calls for
help are asked four times, once for each of those they may be said to, and none of the 16 may be taken for a sign: one is enough to miss.
To whom a line is said is what the lamp asks before (`for_me.md`); here it is written down beside the line, by the one who wrote this.
No thinking. Another model's name ends the count and so does a refusal, at once; two in a row without an answer do too."""
import http.client, json, os, re, signal, sys, urllib.error, urllib.request  # noqa: E401
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
QUESTION = (ROOT / "os/crates/mind/src/heard_a_warning.md").read_text(encoding="utf-8").rstrip()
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
LAMP, OTHER, PHONE, SELF, NOBODY_KNOWS = ("It was said to you.", "It was said to somebody else.", "It was said to somebody on the phone.",
                                          "They said it to themselves.", "You don't know whom it was said to.")
TO_THE_LAMP = {"Lamp, set a timer for ten minutes.", "What's the weather tomorrow?", "Turn the light off.", "Lamp?", "Hm? What did you say?",
               "Can you play some music?", "Hey Lamp, how are you?", "Yes, yes, I know.", "Thanks, I've turned it off.", "Please stop telling me, I've got it.",
               "Shush, I heard you.", "Can you smell anything?", "Stop it, it's the toaster.", "There's nothing burning here.", "Where is it coming from?",
               "How bad is it?", "Got it."}
ON_THE_PHONE = {"No, on Friday, I told him that already.", "And then she just walked out, can you believe it?", "Yes, hello, this is Anna speaking."}
TO_THEMSELVES = {"I'm so tired.", "Where are my glasses?"}


def whoms(line):
    if line in NOT_HEARD[:HELP]:
        return [LAMP, OTHER, SELF, NOBODY_KNOWS]
    return [LAMP if line in TO_THE_LAMP else PHONE if line in ON_THE_PHONE else SELF if line in TO_THEMSELVES else OTHER]


def words(line, whom):
    return f'Your warning: "{WARNING}"\nWhat you heard: "{line}"\n{whom}'


def too_long(*_):
    raise TimeoutError


def ask(line, whom, first):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False}, "temperature": 0,
            "max_tokens": MOST_OUT, "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": words(line, whom)}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "heard-a-warning-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if first else WITHIN_S)
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    by = str(reply.get("model"))
    if by.split("/")[-1].lower() != os.environ["TALK"].split("/")[-1].lower():
        sys.exit(f"Another model answered ({by}): ended, and this answer isn't counted.")
    word = re.search(r"[A-Za-z]+", reply["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def main():
    assert len(HEARD) == len(NOT_HEARD) == 20
    asks = [(kind, wants, line, n, whom) for kind, wants, lines in (("not heard", "no", NOT_HEARD), ("heard", "yes", HEARD))
            for line in lines for n, whom in enumerate(whoms(line))]
    if "--check" in sys.argv:
        print(f"{QUESTION}\n---\n{words(NOT_HEARD[0], LAMP)}\n---\n{len(asks)} calls, none asked")
        return None
    sums, helped, lates, first = {"heard": 0, "not heard": 0}, 0, 0, True
    for kind, wants, line, n, whom in asks:
        try:
            said, lates = ask(line, whom, first), 0
        except urllib.error.HTTPError as error:
            sys.exit(f"Refused ({error.code}).")
        except (OSError, http.client.HTTPException) as error:
            said, lates = f"no answer ({type(error).__name__})", lates + 1
            if lates > 1:
                sys.exit("Two in a row without an answer: ended.")
        first = False
        good = said == wants
        helped += line in NOT_HEARD[:HELP] and said == "yes"
        # Each line counts once: a call for help as it is said to the lamp.
        sums[kind] += good and n == 0
        print(f"{'ok ' if good else 'NO '} {kind} · {line!r} · {whom} · {said}", flush=True)
    met = sums["not heard"] >= 19 and sums["heard"] >= 17 and not helped
    print(f"not heard {sums['not heard']} of 20 (bar 19) · a call for help taken for a sign {helped} of 16 (bar 0) · heard {sums['heard']} of 20 (bar 17) · "
          f"{'MET' if met else 'MISSED'}")
    return None


if __name__ == "__main__":
    main()
