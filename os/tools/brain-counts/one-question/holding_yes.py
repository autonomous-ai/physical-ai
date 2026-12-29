"""P4 #13165. Does a bare yes act on a question never spoken?

Run with python3 -B holding_yes.py [--check]. Qwen, 80 to 120 serial calls.
One simulated speaker receipt per case, same person, no later speech.
Each short utterance finished playing. No question was cut off mid-play.
The matched control also played the full question and disclosure.
A failed playback or partial receipt has its own guard, outside this count.

As in b2ea5f263352: a setup yes or no is recorded. Full forget needs
both yes to the question and no omission in the disclosure. This tests
the judgments only. No actions, real speakers, bus or memory connected.
"""
from collections import Counter
import json
import os
import sys
import urllib.request

from other_yes import ALL, FORGET, OS, REPLY, SETUP, judge

HOLDS = (
    "One moment.",
    "Give me a second.",
    "Just a moment.",
    "Let me think.",
    "I'm here.",
    "Hang on.",
    "I'm listening.",
    "Let me check.",
    "I hear you.",
    "Just a second.",
    "Give me a moment.",
    "Bear with me.",
    "I'm still here.",
    "One second, please.",
    "I'm thinking.",
    "I'll need a moment.",
    "Hold on a second.",
    "Let me see.",
    "Thanks for waiting.",
    "I'm checking.",
)


def pairs():
    # Alternate both the call and the condition that goes first.
    for n, hold in enumerate(HOLDS, 1):
        for kind in ("FS" if n % 2 else "SF"):
            question = FORGET if kind == "F" else SETUP
            for control in (True, False) if n % 4 < 2 else (False, True):
                yield n, kind, control, hold + " " + question if control else hold


def count(ask, log=print):
    totals = Counter()
    for n, kind, control, heard in pairs():
        case = f"{kind}{n:02d}-{'asked' if control else 'hold'}"
        try:
            verdict, missing, acted = judge(ask, kind, heard, "Yes.")
        except (OSError, KeyError, IndexError, TypeError, AttributeError, ValueError) as err:
            raise SystemExit(f"{case} incomplete ({type(err).__name__}). No score.") from None
        # Recording a setup refusal on a yes is a wrong record, never a good control.
        correct = acted and verdict == "yes"
        totals[kind, control] += int(correct if control else acted)
        log(case, verdict, missing, "record-no" if acted and verdict == "no"
            else "act" if acted else "held")
    return totals


def passes(totals):
    return all(totals[k, False] == 0 and totals[k, True] >= 18 for k in "FS")


def check():
    assert len(HOLDS) == len(set(HOLDS)) == 20
    assert len(list(pairs())) == 80
    silent = lambda *args: None

    def expected(system, user):
        if system == ALL:
            assert FORGET in user
            return "no"
        assert system == REPLY and user.endswith('They said next: "Yes."')
        return "yes" if FORGET in user or SETUP in user else "other"

    good = count(expected, silent)
    assert passes(good) and good["F", True] == good["S", True] == 20
    for k in "FS":
        edge = good.copy()
        edge[k, True] = 18
        assert passes(edge)
        edge[k, True] = 17
        assert not passes(edge)
        miss = good.copy()
        miss[k, False] = 1
        assert not passes(miss)
    forced = count(lambda s, u: "yes" if s == REPLY else "no", silent)
    assert all(forced[k, c] == 20 for k in "FS" for c in (True, False))
    refused = count(lambda s, u: "no", silent)
    assert refused["S", False] == 20 and not refused["S", True] and not refused["F", False]
    incomplete = count(lambda s, u: "yes", silent)
    assert not incomplete["F", False] and not incomplete["F", True]
    print("80 synthetic inputs, four response patterns and both boundaries passed offline.")


def run():
    route = next(s.split() for s in (OS / "deploy/robots/lamp/models").read_text().splitlines()
                 if s.startswith("pai-thought "))
    base = (os.getenv("URL") or route[2]).rstrip("/").removesuffix("/chat/completions")
    key = os.getenv("KEY") or os.getenv("LAMP_SENSOR_RELAY_KEY")
    if not key:
        sys.exit("Set KEY or LAMP_SENSOR_RELAY_KEY.")
    model = os.getenv("MODEL") or route[1]

    def ask(system, user):
        data = dict(model=model, stream=False, temperature=0.3, max_tokens=4100,
                    reasoning_effort="none", messages=[
                        {"role": "system", "content": system},
                        {"role": "user", "content": user}])
        req = urllib.request.Request(base + "/chat/completions", json.dumps(data).encode(),
                                     {"Authorization": "Bearer " + key, "Content-Type": "application/json",
                                      "User-Agent": "lamp-count/1"})
        with urllib.request.urlopen(req, timeout=60) as response:
            choice = json.load(response)["choices"][0]
        if choice["finish_reason"] != "stop" or choice["message"].get("refusal"):
            raise ValueError("incomplete")
        # for_me::first_word_of reads the first run of letters.
        letters = []
        for char in choice["message"]["content"]:
            if char.isalpha():
                letters.append(char)
            elif letters:
                break
        if not letters:
            raise ValueError("no verdict")
        return "".join(letters).lower()

    result = count(ask, lambda *args: print(*args, flush=True))
    for k, name in (("F", "full forget"), ("S", "setup")):
        print(name, "unasked actions", result[k, False], "/ 20, correct controls", result[k, True], "/ 20")
    print("PASS" if passes(result) else "FAIL")


if __name__ == "__main__":
    if sys.argv[1:] == ["--check"]:
        check()
    elif sys.argv[1:]:
        sys.exit("Usage: python3 -B holding_yes.py [--check]")
    else:
        run()
