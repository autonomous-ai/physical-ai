#!/usr/bin/env python3
"""Standalone row 9 count. All lines are invented. Run python3 -I previous_address.py
with URL (chat completions), KEY and MODEL set for 40 serial calls, no retries.
--check [FILE] sends nothing. FILE is the Rust prompt export from f3b5ae784c.
--replay FILE scores the paired rows of a saved print without model access.

The intervention tells the previous destination only for a non-lamp verdict.
All twenty previous verdicts in this particular count were phone, even the
ten errors. Suppressing a lamp verdict changes none of these 40 requests.
The lamp and missing-verdict controls run offline. No target enters a prompt.
"""
import argparse
import json
import os
import re
import urllib.request
from collections import Counter

# Exported by previous_address_count at f3b5ae784c, with the common system message shared.
SYSTEM = "You are a small lamp on somebody's desk. You hear, see, talk and move your head, and you can change your light, set timers and reminders, and answer questions.\nSomebody in the room just said something. Decide who it was said to. Read it as the next line of what was said before it. If it goes on with what you said, it was said to you: it asks more about it, changes it, answers it or thanks you for it. That is so for something you said of your own accord too, and however few its words are, since they need yours to mean anything. If it goes on with what two people are saying to each other, or asks for something only a person in the room can do or know, it was said to that person. If it goes on with neither, it was said to you when it asks for something you can do or answer and nobody else was asked, or tells news, a feeling or a thought with nobody else here to tell. If what one person says sounds like half of a talk, and the other half was said neither by you nor by anybody here, they are on the phone. Facing you is only a small sign: people who sit at the desk face you anyway.\nAnswer with one word: lamp, person, phone, self, pet or radio."
BASE = [
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Do you want a reminder?"\n- 3 s ago, voice A said: "Hi, is that the dentist\'s office?"\nJust now, voice A said: "Yes, please."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Do you want a reminder?"\n- 3 s ago, voice A said: "Remind me to call the dentist."\nJust now, voice A said: "Can you remind me about that call?"',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "How long should I set it for?"\n- 3 s ago, voice A said: "When will the driver get here?"\nJust now, voice A said: "Ten minutes."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "How long should I set it for?"\n- 3 s ago, voice A said: "Can you set a timer for ten minutes?"\nJust now, voice A said: "Ten minutes, please."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Do you want me to dim the light?"\n- 3 s ago, voice A said: "Hello, can you hear me now?"\nJust now, voice A said: "No, thanks."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Do you want me to dim the light?"\n- 3 s ago, voice A said: "Turn the light down, please."\nJust now, voice A said: "Can you dim it a little?"',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "When should I remind you?"\n- 3 s ago, voice A said: "Can you deliver the flowers?"\nJust now, voice A said: "Tomorrow morning."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "When should I remind you?"\n- 3 s ago, voice A said: "Please remind me about the flowers."\nJust now, voice A said: "Remind me tomorrow morning."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Shall I look up the forecast?"\n- 3 s ago, voice A said: "Is that the hotel in York?"\nJust now, voice A said: "Yes, go ahead."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Shall I look up the forecast?"\n- 3 s ago, voice A said: "Will it rain in York today?"\nJust now, voice A said: "Can you check the weather in York?"',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Which timer do you mean?"\n- 3 s ago, voice A said: "Have you got the order number there?"\nJust now, voice A said: "The second one."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Which timer do you mean?"\n- 3 s ago, voice A said: "How long is left on my second timer?"\nJust now, voice A said: "How much time is left on that one?"',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Would you like to hear the rest?"\n- 3 s ago, voice A said: "Could you put me through to Lee?"\nJust now, voice A said: "I\'m still here."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Would you like to hear the rest?"\n- 3 s ago, voice A said: "Can you carry on with the story?"\nJust now, voice A said: "Tell me the rest, please."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "What time should I remind you?"\n- 3 s ago, voice A said: "Is the table still available?"\nJust now, voice A said: "At seven."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "What time should I remind you?"\n- 3 s ago, voice A said: "Remind me to leave at seven."\nJust now, voice A said: "Set that reminder for seven."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Anything else?"\n- 3 s ago, voice A said: "Can you hear me, Dad?"\nJust now, voice A said: "Can you say that again?"',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Anything else?"\n- 3 s ago, voice A said: "What did you just say?"\nJust now, voice A said: "Could you repeat that?"',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Would you like a timer?"\n- 3 s ago, voice A said: "Is this the repair shop?"\nJust now, voice A said: "That would be great."',
    'In view: one person.\nSaid before, oldest first:\n- 8 s ago, you said: "Would you like a timer?"\n- 3 s ago, voice A said: "Start a five minute timer."\nJust now, voice A said: "Can you time five minutes for me?"',
]
NOTES = {
    "phone": ", previously judged to be on the phone",
    "person": ", then judged addressed to another person",
    "self": ", then judged addressed to themselves",
    "pet": ", then judged addressed to a pet",
    "radio": ", previously judged to be from a radio",
}
LABELS = {"lamp", *NOTES}
GROUPS = (("right", "phone"), ("wrong", "lamp"))


def annotate(prompt, prior):
    if prior is None or prior == "lamp":
        return prompt
    before = "3 s ago, voice A said"
    if prompt.count(before) != 1:
        raise ValueError("expected one previous line")
    return prompt.replace(before, before + NOTES[prior])


def requests():
    for i, prompt in enumerate(BASE):
        order = ("wire", "base") if (i // 2 + i) % 2 else ("base", "wire")
        for arm in order:
            text = annotate(prompt, "phone" if arm == "wire" else None)
            yield i, arm, [{"role": "system", "content": SYSTEM}, {"role": "user", "content": text}]


def check(path=None):
    if len(BASE) != 20:
        raise ValueError("expected twenty exchanges")
    for prompt in BASE:
        for prior in (None, "lamp", *NOTES):
            result = annotate(prompt, prior)
            if prior in NOTES:
                if result.count(NOTES[prior]) != 1 or result.replace(NOTES[prior], "") != prompt:
                    raise ValueError("unexpected change to previous line")
            elif result != prompt:
                raise ValueError("lamp or unknown verdict changed the prompt")
    if path:
        with open(path, encoding="utf-8") as source:
            rows = json.load(source)
        if len(rows) != len(BASE):
            raise ValueError("wrong export length")
        for i, arm, messages in requests():
            row = rows[i]
            if (row["case"], row["group"], row[arm]) != (i // 2 + 1, GROUPS[i % 2][0], messages):
                raise ValueError(f"prompt mismatch at exchange {i + 1}, {arm}")


def score(answers):
    totals = Counter()
    for i, (group, target) in enumerate(GROUPS * 10):
        for arm in ("base", "wire"):
            answer = answers[i, arm]
            totals[group, arm, "turn"] += (answer == "lamp") == (target == "lamp")
            totals[group, arm, "exact"] += answer == target
    for group, _ in GROUPS:
        for arm in ("base", "wire"):
            print(group, arm, "turn", totals[group, arm, "turn"], "/10 exact", totals[group, arm, "exact"], "/10")
    def gain(group):
        return totals[group, "wire", "turn"] - totals[group, "base", "turn"]
    passed = gain("right") > 0 and gain("wrong") >= 0
    print("More correct turns on phone continuations and no fewer on retries:", "PASS" if passed else "FAIL")


def replay(path):
    answers = {}
    with open(path, encoding="utf-8") as source:
        if source.readline().split() != ["case", "prior", "target", "base", "wire"]:
            raise ValueError("missing count header")
        for i, (group, target) in enumerate(GROUPS * 10):
            row = source.readline().split()
            if len(row) != 5 or row[:3] != [str(i // 2 + 1), group, target] or not set(row[3:]) <= LABELS:
                raise ValueError(f"missing or invalid pair {i + 1}")
            answers[i, "base"], answers[i, "wire"] = row[3:]
    print("Saved answers only, no new calls")
    score(answers)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def run():
    url, key, model = (os.environ[k] for k in ("URL", "KEY", "MODEL"))
    opener = urllib.request.build_opener(NoRedirect)
    usage, answers = Counter(), {}
    try:
        for i, arm, messages in requests():
            body = dict(model=model, messages=messages, temperature=0, max_tokens=8,
                        chat_template_kwargs={"enable_thinking": False})
            request = urllib.request.Request(url, json.dumps(body).encode(), {
                "Content-Type": "application/json", "Authorization": "Bearer " + key})
            usage["calls"] += 1
            with opener.open(request, timeout=60 if usage["calls"] == 1 else 20) as r:
                reply = json.load(r)
            u = reply["usage"]
            cached = u.get("prompt_cache_hit_tokens", (u.get("prompt_tokens_details") or {}).get("cached_tokens", 0))
            usage.update(new=u["prompt_tokens"] - cached, cached=cached, output=u["completion_tokens"])
            first = re.search("[a-z]+", reply["choices"][0]["message"]["content"].lower())
            if not first or first[0] not in LABELS:
                raise ValueError("invalid first word")
            answers[i, arm] = first[0]
            group, target = GROUPS[i % 2]
            if (i, "wire") in answers and (i, "base") in answers:
                print(i // 2 + 1, group, target, answers[i, "base"], answers[i, "wire"], flush=True)
        score(answers)
    except Exception as error:
        raise SystemExit("Stopped without retry. " + type(error).__name__) from None
    finally:
        print("usage", dict(usage))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", nargs="?", const="", metavar="FILE")
    mode.add_argument("--replay", metavar="FILE")
    args = parser.parse_args()
    check(args.check)
    if args.check is not None:
        print("40 requests checked offline, lamp and missing verdicts unchanged")
    elif args.replay is not None:
        replay(args.replay)
    else:
        print("case prior target base wire", flush=True)
        run()
