"""Offline by default. Compare only the first addressee question on fixed invented histories.

python3 -B among.py --show 23
python3 -B among.py --url .../chat/completions --key-file FILE --model NAME --minutes MINUTES
Use the approved small-question slot only. No recordings or answers go to disk.
The 40 scripted lines come from first/talks-20 others-forty.json. Speaker
assignments come from the script. Ages, earlier judgments, gaze and lamp
replies are synthetic, never the words or observations from a real run.
"""

import argparse
import http.client
import json
import re
import signal
import sys
import time
import urllib.request
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
NOTES = {
    "person": "You thought this was said to another person.",
    "phone": "You thought this was said on the phone.",
    "lamp": "You took this to be for you.",
    "name": "You heard your name.",
}
TURNS = {
    True: "Since your last reply, you saw someone turn toward you.",
    False: "Since your last reply, you saw no one turn toward you.",
}
# What it might have answered in the conversation. Synthetic interruptions.
REPLIES = {
    7: "I didn't hear him.",
    9: "I can't tell.",
    11: "I can't close a window.",
    13: "I can only turn down my own light.",
    15: "You're welcome.",
    16: "What would you like me to look at?",
    21: "How do you like it?",
    22: "I don't have any other lamps.",
    23: "That sounds lovely.",
    24: "Yes, I can dim my light.",
    26: "That sounds annoying.",
    28: "I don't know where they bought it.",
    30: "Thank you.",
}
# Corrections after an earlier miss, and real continuations with or without a turn.
ASKS = [
    "Set my seven minute tea timer.",
    "How long is left on my timer?",
    "Can you make your ring blue?",
    "What did I ask you to remember yesterday?",
    "Could you lower your own light a little?",
    "Remind me to call Anna after lunch.",
    "Can you point your head at my book?",
    "Will you turn your own light off at ten?",
    "Show me your happy dance.",
    "What time is it in Hanoi right now?",
]
FOLLOWS = [
    ("How old is the moon?", "About four and a half billion years.", "And the sun?"),
    ("Set a timer.", "For how long?", "Five minutes."),
    ("Can you dim your light?", "How dim?", "Halfway."),
    ("What time is it in London?", "It's noon there.", "And in Paris?"),
    ("Remind me to get milk.", "When?", "Tomorrow morning."),
    ("Tell me something about owls.", "Owls can fly quietly.", "Why?"),
    ("What did I just ask?", "You asked about the train.", "And before that?"),
    ("What timers are running?", "The tea timer.", "Stop that one."),
    ("Can you turn blue?", "Like this?", "A bit darker."),
    ("Can you read this?", "I can't see it yet.", "How about now?"),
]


def cases():
    script = json.loads((HERE / "among40.json").read_text())
    assert len(script) == 40
    # Each of the four ten-line scenes starts on its own. For 7,9,13,22
    # the preceding lines were left to the two people. Keep the histories
    # fixed across variants, even if the model would have judged differently.
    for i, (key, voice, words) in enumerate(script, 1):
        prefix = []
        for j in range(max(i - 5, i - (i - 1) % 10), i):
            earlier, speaker, quote = script[j - 1]
            reply = REPLIES.get(j) if i not in (7, 9, 13, 22) else None
            prior = (
                ("name" if j == 21 else "lamp")
                if reply
                else ("phone" if earlier.startswith("phone") else "person")
            )
            prefix.append((speaker, quote, prior))
            if reply:
                prefix.append(("you", reply, None))
        yield i, "others", prefix, voice, words, False
    for i, words in enumerate(ASKS, 41):
        prior = [
            ("Daniel", "Where did you leave my book?", "person"),
            ("Samantha", "On the table.", "person"),
        ]
        if i % 2:
            prior.append(("Daniel", words, "person"))
        yield i, "direct", prior, "Daniel", words, None
    for i, (before, reply, words) in enumerate(FOLLOWS, 51):
        yield (
            i,
            "follow",
            [("Daniel", before, "lamp"), ("you", reply, None)],
            "Daniel",
            words,
            i % 2 == 0,
        )


def render(case, notes, turn):
    _, _, prior, voice, words, turned = case
    voices = {}

    def who(s):
        if s == "you":
            return "you"
        return voices.setdefault(s, "voice " + chr(65 + len(voices)))

    out = ["In view: two people."]
    if turned is True:
        out.append("The one who spoke turned to you as they began.")
    out.append("Said before, oldest first:")
    if not prior:
        out.append("- nothing")
    for i, (speaker, text, call) in enumerate(prior):
        note = f" ({NOTES[call]})" if notes and call else ""
        out.append(
            f'- {4 * (len(prior) - i)} s ago, {who(speaker)} said: "{text}"{note}'
        )
    if turn and turned is not None and any(s == "you" for s, _, _ in prior):
        out.append(TURNS[turned])
    out.append(f'Just now, {who(voice)} said: "{words}"')
    return "\n".join(out)


def forms(case):
    return [
        render(case, False, False),
        render(case, True, False),
        render(case, True, True),
    ]


def payload(model, system, prompt):
    return {
        "model": model,
        "temperature": 0,
        "max_tokens": 8,
        "chat_template_kwargs": {"enable_thinking": False},
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt},
        ],
    }


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def timeout(*_):
    raise TimeoutError


def ask(opener, url, key, data, seconds, usage):
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        req = urllib.request.Request(
            url,
            data=json.dumps(data).encode(),
            headers={
                "Content-Type": "application/json",
                "Authorization": "Bearer " + key,
            },
        )
        usage["calls"] += 1
        with opener.open(req, timeout=seconds) as response:
            row = json.load(response)
        counts = row["usage"]
        cached = counts.get(
            "prompt_cache_hit_tokens",
            (counts.get("prompt_tokens_details") or {}).get("cached_tokens", 0),
        )
        usage["new"] += counts["prompt_tokens"] - cached
        usage["cached"] += cached
        usage["output"] += counts["completion_tokens"]
        word = re.search("[a-z]+", row["choices"][0]["message"]["content"].lower())
        if not word or word[0] not in (
            "lamp",
            "person",
            "phone",
            "self",
            "pet",
            "radio",
        ):
            raise ValueError("no valid first word")
        return word[0]
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--show", type=int)
    p.add_argument("--url")
    p.add_argument("--key-file", type=Path)
    p.add_argument("--model")
    p.add_argument("--minutes", type=float)
    args = p.parse_args()
    system = (MIND / "for_me.md").read_text().rstrip()
    data = list(cases())
    size = sum(len(set(forms(case))) for case in data)
    if size > 150:
        p.error("exceeds 150 calls")
    print("planned calls", size)
    if args.show:
        print(system, *forms(data[args.show - 1]), sep="\n\n")
        return
    if not args.url:
        return
    if not (args.key_file and args.model and args.minutes and 0 < args.minutes <= 10):
        p.error("set --key-file --model --minutes (at most 10)")
    key = args.key_file.read_text().strip()
    if not key:
        p.error("empty key file")
    signal.signal(signal.SIGALRM, timeout)
    stop = time.monotonic() + args.minutes * 60
    usage = Counter()
    totals = Counter()
    opener = urllib.request.build_opener(NoRedirect)
    print("case group base earlier both")
    try:
        for case in data:
            i, group = case[:2]
            variants = forms(case)
            results = {}
            for text in dict.fromkeys(variants):
                left = stop - time.monotonic()
                if left <= 0:
                    raise TimeoutError
                results[text] = ask(
                    opener,
                    args.url,
                    key,
                    payload(args.model, system, text),
                    min(left, 20),
                    usage,
                )
            answers = [results[text] for text in variants]
            print(i, group, *answers, flush=True)
            for k, word in enumerate(answers):
                totals[group, k] += int(word == "lamp")
    except (
        OSError,
        TypeError,
        AttributeError,
        LookupError,
        ValueError,
        http.client.HTTPException,
    ) as e:
        sys.exit(f"STOP at case {i}, {type(e).__name__}. No retry.")
    finally:
        print("usage", dict(usage), flush=True)
    for group in ("others", "direct", "follow"):
        print(group, "taken", *[totals[group, k] for k in range(3)])


if __name__ == "__main__":
    main()
