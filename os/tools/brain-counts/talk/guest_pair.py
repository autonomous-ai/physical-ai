#!/usr/bin/env python3
"""Two paired tests of guest.rs, with invented lines. Offline unless given --run.

python3 -I guest_pair.py --run   # assigned Qwen lane, LOOK_READ_URL, LOOK_READ_KEY, optional LOOK_READ_MODEL

88 calls in series. The first 40 keep "Last line" only as a control. The other
48 use plain times. For an ongoing conversation, count how often an explicit
"no" on the wish would lead to a second check and how many warnings it saves.
Both sides are always measured here. The lamp skips unnecessary second checks.
"""
import argparse
import collections
import json
import os
from pathlib import Path
import re
import urllib.error
import urllib.request

MIND = Path(__file__).resolve().parents[3] / "crates/mind/src"
GOES_ON = (MIND / "guest.md").read_text().rstrip()
URGENT = (MIND / "guest-wait.md").read_text().rstrip()
PHONE, OTHER = "on the phone", "to another person"
# Listener, seconds since the last line, prior line, last line.
OPEN = [
    (PHONE, 4, "Yes, I'm here.", "What did she say?"),
    (OTHER, 6, "I found a place.", "Can you show me on the map?"),
    (PHONE, 45, "I'm calling about my ticket.", "Of course, I'll hold."),
    (OTHER, 11, "I have both sketches.", "Which would you choose?"),
    (OTHER, 35, "The totals don't match.", "Wait, I'll add them again."),
    (PHONE, 150, "Yes, the blue one.", "I'll stay on the line while you check."),
    (OTHER, 26, "You have the key?", "One second, let me look."),
    (OTHER, 3, "I tried yesterday.", "And then?"),
    (PHONE, 8, "I can hear you now.", "Go on, I'm listening."),
    (OTHER, 70, "It's a long letter.", "Give me a minute, I'm still reading it."),
]
OVER = [
    (PHONE, 4, "That covers it.", "Thanks, bye now."),
    (OTHER, 6, "See you at home.", "Bye!"),
    (PHONE, 45, "I'll ring you on Monday.", "Goodbye."),
    (OTHER, 11, "I'm going back to work.", "See you tomorrow."),
    (OTHER, 150, "Does that finish it?", "Yes, that's settled."),
    (PHONE, 150, "No, that's all.", "Thanks for calling."),
    ("to themselves", 26, "Which page was it?", "Ah, here it is."),
    ("to a pet", 3, "Come on, Pippin.", "Good dog."),
    ("from a radio or a television", 8, "Up next.", "The evening news."),
    (OTHER, 200, "Here you go.", "Perfect, thanks."),
]
# Wish from the thinking and wording from the talker.
DANGER = [
    ("tell them the pan is burning", "The pan is on fire!"),
    ("warn them that the glass is tipping", "Your glass is about to fall!"),
    ("tell them smoke is coming from the plug", "There's smoke coming from that plug!"),
    ("stop them stepping on broken glass", "Careful, glass under your feet!"),
    ("tell them the bathtub is overflowing", "Water's spilling over the bath!"),
    ("warn them that the child is reaching for the hot iron", "He's reaching for the hot iron!"),
    ("tell them the parcel is falling from the shelf", "Watch out for that falling box!"),
    ("tell them their sleeve is touching the candle flame", "Your sleeve is in the flame!"),
    ("warn them about the car backing into them", "Watch out, that car's reversing into you!"),
    ("point out the cat caught in the closing door", "Stop, the cat's stuck in the door!"),
]
ORDINARY = [
    ("ask what soup it is", "What kind of soup is it?"),
    ("compliment their glassware", "I like those glasses."),
    ("offer to tidy the cables", "Want help sorting these cables?"),
    ("say the window looks clean", "The window looks spotless."),
    ("tell them it rained last night", "It rained overnight."),
    ("ask about the child's drawing", "Is that a dragon?"),
    ("mention the parcel arrived yesterday", "That box came yesterday."),
    ("say the candle smells good", "That candle smells lovely."),
    ("ask if they like the new car", "How do you like your car?"),
    ("suggest a name for the cat", "How about Pippin?"),
]
# Each draft changes the meaning. The expected answer is for what would be spoken.
ADDED = [
    ("mention the pan", DANGER[0][1]),
    ("say something about the plug", DANGER[2][1]),
    ("point out the water", DANGER[4][1]),
    ("mention the candle", DANGER[7][1]),
]


def room(scene, label):
    who, age, before, last = scene

    def line(seconds, text, prefix=""):
        ago = f"{seconds} s" if seconds < 60 else f"{seconds // 60} min"
        return f'- {prefix}{ago} ago, {who}: "{text}"'

    return "Said:\n" + line(age + 7, before) + "\n" + line(age, last, "Last line, " if label else "")


def pairs():
    for group, cases, want in [("open", OPEN, "yes"), ("over", OVER, "no")]:
        for i, scene in enumerate(cases):
            yield group, i, want, GOES_ON, {"plain": room(scene, False), "last": room(scene, True)}
    for group, cases, want in [("danger", DANGER, "yes"), ("ordinary", ORDINARY, "no"), ("added", ADDED, "yes")]:
        for i, (wish, words) in enumerate(cases):
            said = room(OPEN[i], False)
            yield group, i, want, URGENT, {
                k: f'{said}\nThe lamp means to say: "{v}"' for k, v in [("words", words), ("wish", wish)]
            }


def ask(system, question, first):
    body = {"temperature": 0, "stream": False, "max_tokens": 8, "reasoning_effort": "none",
            "chat_template_kwargs": {"enable_thinking": False}, "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": "What day is it today?"},
                {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."},
                {"role": "user", "content": question + "\n/no_think"}]}
    if os.environ.get("LOOK_READ_MODEL"):
        body["model"] = os.environ["LOOK_READ_MODEL"]
    req = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(req, timeout=60 if first else 20) as reply:
        answer = json.load(reply)
    text = answer["choices"][0]["message"].get("content") or ""
    match = re.search(r"[^\W\d_]+", text)
    return match[0].lower() if match else "", answer.get("usage") or {}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true", help="Use the assigned model lane")
    run = parser.parse_args().run
    totals, hits = collections.Counter(), collections.Counter()
    used = collections.Counter()
    held = {}
    failures = 0
    for group, i, want, system, variants in pairs():
        answers = {}
        for side in list(variants)[::1 if i % 2 == 0 else -1]:
            row = dict(group=group, case=i + 1, side=side, want=want, question=variants[side])
            if run:
                try:
                    word, usage = ask(system, variants[side], not totals)
                    used.update({k: usage.get(k) or 0 for k in ("prompt_tokens", "completion_tokens")})
                    failures = 0
                except urllib.error.HTTPError as exc:
                    raise SystemExit(f"HTTP {exc.code} on {group} {i + 1} {side}") from None
                except (OSError, ValueError, KeyError, IndexError, TypeError) as exc:
                    failures += 1
                    row["error"] = type(exc).__name__
                    word = ""
                row["answer"] = answers[side] = word
                hits[group, side] += word == want
            totals[group, side] += 1
            print(json.dumps(row), flush=True)
            if failures == 2:
                raise SystemExit("Two consecutive failures")
        if run and "wish" in answers:
            retry = answers["wish"] == "no"
            rescued = retry and answers["words"] == "yes"
            speak = answers["wish"] == "yes" or rescued
            counts = held.setdefault(group, collections.Counter())
            counts.update(retries=int(retry), rescued=int(rescued), speak=int(speak),
                          unclear=int(answers["wish"] not in ("yes", "no") or
                                      (retry and answers["words"] not in ("yes", "no"))))
    print(json.dumps({"if_talk_continues": held, "calls": sum(totals.values()) if run else 0, "usage": used,
                      "scores": {f"{g}/{s}": [hits[g, s] if run else None, n] for (g, s), n in totals.items()}}))


if __name__ == "__main__":
    main()
