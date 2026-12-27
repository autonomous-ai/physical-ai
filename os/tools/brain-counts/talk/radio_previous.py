#!/usr/bin/env python3
"""Compare the talk judge with and without the previous radio verdict (#13006).

Only invented speech. No view of a person, no voice number, no name detector.
The first ten histories each lead to both a TV fragment and a real question.
The last four start with a *wrong* radio verdict and test a person's retry.
The judge sees neither the expected answer nor the current line's source.

python3 -I radio_previous.py --check                 offline
python3 -I radio_previous.py --replay saved.txt      offline
python3 -I radio_previous.py                         URL, KEY, MODEL, 48 calls
"""
import argparse
import json
import os
import re
import urllib.request
from collections import Counter

# System and user messages exported from Heard::of and asked_in(YOURS_FIRST)
# at 7b7ea5f098. The same files stand at 62a3061d75. The history entries
# end at 97 and optionally 99 s. The new line starts at 100 and ends at 102.
SYSTEM = (
    "You are a small lamp on somebody's desk. You hear, see, talk and move your head, and you can change your light, set timers and reminders, and answer questions.\n"
    'Somebody in the room just said something. Decide who it was said to. Read it as the next line of what was said before it. If it goes on with what you said, it was said to you: it asks more about it, changes it, answers it or thanks you for it. That is so for something you said of your own accord too, and however few its words are, since they need yours to mean anything. If it goes on with what two people are saying to each other, or asks for something only a person in the room can do or know, it was said to that person. If it goes on with neither, it was said to you when it asks for something you can do or answer and nobody else was asked, or tells news, a feeling or a thought with nobody else here to tell. If what one person says sounds like half of a talk, and the other half was said neither by you nor by anybody here, they are on the phone. Facing you is only a small sign: people who sit at the desk face you anyway.\n'
    'Answer with one word: lamp, person, phone, self, pet or radio.'
)
CASES = [
    ('For five hundred points, name the capital of Finland.', '', 'Start the timer.', 'How long is left on my timer?'),
    ('This is Radio Nine with the news at six.', '', 'What time is it?', 'Could you tell me the time?'),
    ('The afternoon forecast follows the traffic report.', '', 'Will it rain tomorrow?', 'Should I bring an umbrella tomorrow?'),
    ('We will keep you informed as the story develops.', '', 'Tell me more.', 'What did the newsreader just say?'),
    ('Welcome back to our weekly science quiz.', '', 'What is six times eight?', 'Can you tell me what six times eight is?'),
    ('Parliament will vote on the bill this evening.', 'After the break.', 'What do you think?', 'Can you explain what a bill is?'),
    ("You're listening to the evening phone-in.", 'Our next caller.', 'Can you hear me?', 'Did you hear what they said?'),
    ('Stay tuned for our drama series after the news.', 'It was getting late.', 'Turn the light down.', 'Can you dim your light a little?'),
    ('At half time the home side still leads by one.', "And we're back.", 'How long is left?', 'How long until my alarm?'),
    ("Here's our special guest on tonight's cooking show.", "That's enough.", 'Five more minutes please.', 'Can you set a five minute timer?'),
    ("What's the weather today?", '', '', "I asked if it's going to rain."),
    ('Please set a timer for ten minutes.', '', '', 'Can you start my timer please?'),
    ('Can you tell me about the moon?', '', '', 'How far away is it?'),
    ('Would you turn down your light?', '', '', 'A little dimmer please.'),
]

LABELS = {"lamp", "radio", "person", "self", "phone", "pet"}
NOTE = ", previously judged to be from a radio"
EARLIER = "- 5 s ago, somebody said"
HEADER = "case group base radio_note"


def pairs():
    for i, (prior, between, fragment, question) in enumerate(CASES, 1):
        prefix = 'In view: nobody.\nSaid before, oldest first:\n'
        prefix += f'{EARLIER}: "{prior}"\n'
        if between:
            prefix += f'- 3 s ago, somebody said: "{between}"\n'
        for group, line in [("tv", fragment), ("person" if fragment else "retry", question)]:
            if line:
                yield (i, group), prefix + f'Just now, somebody said: "{line}"'


def messages(text, note):
    if note:
        text = text.replace(EARLIER, EARLIER + NOTE, 1)
    return [{"role": "system", "content": SYSTEM}, {"role": "user", "content": text}]


def check(export):
    rows = list(pairs())
    if Counter(group for (_, group), _ in rows) != {"tv": 10, "person": 10, "retry": 4}:
        raise ValueError("incomplete groups")
    for _, text in rows:
        after = messages(text, True)[1]["content"]
        if after.count(NOTE) != 1 or after.replace(NOTE, "") != text:
            raise ValueError("unexpected change outside the earlier verdict")
    if export:
        with open(export, encoding="utf-8") as source:
            if json.load(source) != [messages(text, False) for _, text in rows]:
                raise ValueError("different from the Rust messages")


def score(results):
    lost = []
    for group in ("tv", "person", "retry"):
        rows = [(i, answers) for (i, kind), answers in results.items() if kind == group]
        lamp = [sum(pair[arm] == "lamp" for _, pair in rows) for arm in (0, 1)]
        print(group, len(rows), "taken for lamp:", *lamp)
        if group == "tv":
            better = lamp[1] < lamp[0]
        else:
            lost.extend(i for i, (a, b) in rows if a == "lamp" and b != "lamp")
    print("Lost individual questions or retries:", lost or "none")
    print("Fewer TV interruptions and no new loss:", "PASS" if better and not lost else "FAIL")


def replay(path):
    with open(path, encoding="utf-8") as source:
        if source.readline().strip() != HEADER:
            raise ValueError("missing header")
        results = {}
        for key, _ in pairs():
            row = source.readline().split()
            if len(row) != 4 or row[:2] != [str(key[0]), key[1]] or not set(row[2:]) <= LABELS:
                raise ValueError(f"missing or invalid pair {key}")
            results[key] = row[2:]
        if any(line.split() and line.split()[0].isdigit() for line in source):
            raise ValueError("extra result")
    score(results)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def run():
    url, key, model = (os.environ[k] for k in ("URL", "KEY", "MODEL"))
    opener = urllib.request.build_opener(NoRedirect)
    usage, results = Counter(), {}
    print(HEADER, flush=True)
    try:
        for case, text in pairs():
            i, group = case
            first = (i + (group == "person")) % 2
            answers = {}
            for arm in (first, 1 - first):
                body = dict(model=model, messages=messages(text, arm), temperature=0, max_tokens=8,
                            chat_template_kwargs={"enable_thinking": False})
                request = urllib.request.Request(url, json.dumps(body).encode(), {
                    "Content-Type": "application/json", "Authorization": "Bearer " + key})
                usage["calls"] += 1
                with opener.open(request, timeout=60 if usage["calls"] == 1 else 20) as response:
                    reply = json.load(response)
                u = reply["usage"]
                details = u.get("prompt_tokens_details") or {}
                cached = u.get("prompt_cache_hit_tokens", details.get("cached_tokens", 0))
                usage.update(new=u["prompt_tokens"] - cached, cached=cached, output=u["completion_tokens"])
                word = re.search("[a-z]+", reply["choices"][0]["message"]["content"].lower())
                if not word or word[0] not in LABELS:
                    raise ValueError("invalid label")
                answers[arm] = word[0]
            results[case] = (answers[0], answers[1])
            print(*case, *results[case], flush=True)
        score(results)
    except Exception as error:
        raise SystemExit("Stopped without retry. " + type(error).__name__) from None
    finally:
        print("usage", dict(usage))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", nargs="?", const="", metavar="EXPORT")
    mode.add_argument("--replay", metavar="FILE")
    args = parser.parse_args()
    check(args.check)
    if args.check is not None:
        print("24 pairs checked offline")
    elif args.replay:
        replay(args.replay)
    else:
        run()
