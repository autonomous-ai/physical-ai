#!/usr/bin/env python3
"""A line that begins with the sound of the lamp's name: did they call it? 100 lines that do and 40 that don't (lines.py), each where it would be said.

    python3 named.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4]

The first round (26 Dec, the PM on #12964, 15:20) put any line in any room, and no way held the bar: of 100 calls at most one lost, of 40 others at most four
answered. Now one fact more is told from way to way:

`room`: who is in view and what was said before. `names`: and the names of the people it knows. `all`: and whose voice it was, and whether they turned to it.
Those three by called_by_name.md, a yes or a no. `which`: all of that, and who or what they meant (which_name.md). `judge`: all of that, by its question today.

700 asks. Python alone; the key comes from a file. With --dry it prints one ask of each kind and asks nobody."""
import argparse, collections, concurrent.futures, json, os, re, time, urllib.request
from lines import ABOUT, ALONE, CALLS, PLACES

p = argparse.ArgumentParser()
p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model", default="qwen/qwen4-35b-a3b")
p.add_argument("--at-once", type=int, default=4); p.add_argument("--dry", action="store_true")
A = p.parse_args()
KEY = open(A.key_file).read().strip() if A.key_file else ""
MIND = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../crates/mind/src")
read = lambda name: open(os.path.join(MIND, name)).read().rstrip()
# As for_me.rs has it once the ears have said how sure they are.
JUDGE = (read("for_me.md")
         .replace("Somebody in the room just said something. Decide who it was said to.",
                  "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all.")
         .replace("Answer with one word: lamp, person, phone, self, pet or radio.",
                  "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it."))
HEARD = "By the sound of its beginning you are 97 of 100 sure that you heard your name.\n"
OWN, WHICH = read("called_by_name.md"), open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "which_name.md")).read().rstrip()
# The question, the word that means a call, and what is told: names, and the voice with its turn.
WAYS = {"room": (OWN, "yes", False, False), "names": (OWN, "yes", True, False), "all": (OWN, "yes", True, True),
        "which": (WHICH, "me", True, True), "judge": (JUDGE, "lamp", True, True)}
VIEW = ("nobody", "one person", "two people", "3 people")
# How they stood to it, one line after the other: people who call mostly turn to it, others mostly don't, and both do either.
TURNED = {"calls": ("turned to you as they began", "was facing you before they spoke too", "turned to you as they began", "", "is turned away from you"),
          "about": ("is turned away from you", "was facing you before they spoke too", "", "is turned away from you", "turned to you as they began")}


def told(line, place, turned, names, whole):
    known, faces, before = place[:3]
    text = f"In view: {VIEW[faces]}.\n"
    if whole and turned and faces:
        text += f"The one who spoke {turned}.\n"
    if names:
        text += f"People you know here: {known}.\n"
    text += "Said before, oldest first:\n"
    for n, said in enumerate(before):
        who, words = said.split(": ", 1)
        text += f'- {6 + 7 * (len(before) - 1 - n)} s ago, {who if who == "you" else "voice " + who} said: "{words}"\n'
    if not before:
        text += "- nothing\n"
    # In a talk the other one of the two speaks now.
    last = before[-1].split(": ", 1)[0] if before else "B"
    who = f"voice {'B' if last == 'A' else 'A'}" if whole else "somebody"
    return f'{text}{HEARD}Just now, {who} said: "{line}"\nBy the sound alone you are 97 of 100 sure that a person spoke just now.'


def ask(job):
    way, _, line, place, turned = job
    question, _, names, whole = WAYS[way]
    body = {"model": A.model, "temperature": 0, "max_tokens": 8, "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False},
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": told(line, place, turned, names, whole)}]}
    if A.dry:
        return json.dumps(body, indent=1), 0
    request = urllib.request.Request(A.url, json.dumps(body).encode(),
                                     {"Content-Type": "application/json", "User-Agent": "lamp-count", "Authorization": "Bearer " + KEY})
    for wait in (1, 3, 9, None):
        began = time.monotonic()
        try:
            answer = json.load(urllib.request.urlopen(request, timeout=20))["choices"][0]["message"]["content"]
            return (re.findall("[a-z]+", answer.lower()) or ["none"])[0], time.monotonic() - began
        except (OSError, KeyError, ValueError):
            if wait is None:
                return "no answer", time.monotonic() - began
            time.sleep(wait)


said = [("calls", line, PLACES[n % len(PLACES)] if n < 60 else ALONE[n % len(ALONE)]) for n, line in enumerate(CALLS)]
said += [("about", line, place) for place in PLACES for line in place[3]]
jobs = [(way, kind, line, place, TURNED[kind][n % 5]) for way in WAYS for n, (kind, line, place) in enumerate(said)]
assert (len(CALLS), len(ABOUT), len(jobs)) == (100, 40, 700), (len(CALLS), len(ABOUT), len(jobs))
if A.dry:
    for way in WAYS:
        print("##", way, ask((way, "about", *said[100][1:], TURNED["about"][0]))[0])
    raise SystemExit
with concurrent.futures.ThreadPoolExecutor(A.at_once) as pool:
    answers = list(pool.map(ask, jobs))
counts, took, wrong = collections.Counter(), collections.defaultdict(list), collections.defaultdict(list)
for (way, kind, line, *_), (word, seconds) in zip(jobs, answers):
    # With no answer the name stands, as in the mind.
    called = word in (WAYS[way][1], "no answer")
    counts[way, kind, called] += 1
    counts[way, "none"] += word == "no answer"
    took[way].append(seconds)
    if called != (kind == "calls"):
        wrong[way].append(f"{'lost' if kind == 'calls' else 'answered'}: {line} ({word})")
for way in WAYS:
    seconds = sorted(took[way])
    print(f"{way}: {counts[way, 'calls', False]} of 100 calls lost, {counts[way, 'about', True]} of 40 others answered, {counts[way, 'none']} with no answer; "
          f"{seconds[len(seconds) // 2]:.2f} s in the middle, {seconds[len(seconds) * 9 // 10]:.2f} nine of ten")
for way in WAYS:
    print(f"\n## {way}", *wrong[way], sep="\n")
