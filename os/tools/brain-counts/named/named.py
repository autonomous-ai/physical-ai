#!/usr/bin/env python3
"""A line that begins with the lamp's name: did they call it? 100 lines that do and 40 that don't (lines.py), asked three ways of the judge.

    python3 named.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4]

`today`: the judge's own question (os/crates/mind/src/for_me.md), which a named line isn't asked now. `told`: the same, and how sure it is of its name by the sound. `own`: a question
of its own (os/crates/mind/src/called_by_name.md). The bar (the PM, #12964, 26 Dec 14:51): of 100 calls at most one lost, of 40 others at most four answered.
420 asks. Python alone; the key comes from a file. With --dry it prints one ask of each kind and asks nobody."""
import argparse, collections, concurrent.futures, json, os, re, time, urllib.request
from lines import ABOUT, CALLS, ROOMS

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
WAYS = {"today": (JUDGE, "", "lamp"), "told": (JUDGE, HEARD, "lamp"), "own": (read("called_by_name.md"), HEARD, "yes")}


def told(line, room, more):
    view, before = room
    said = "".join(f'- {ago} s ago, {who} said: "{words}"\n' for ago, who, words in before) or "- nothing\n"
    return (f'{view}Said before, oldest first:\n{said}{more}Just now, somebody said: "{line}"\n'
            "By the sound alone you are 97 of 100 sure that a person spoke just now.")


def ask(job):
    way, line, room = job
    question, more, _ = WAYS[way]
    body = {"model": A.model, "temperature": 0, "max_tokens": 8, "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False},
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": told(line, room, more)}]}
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


jobs = [(way, kind, line, ROOMS[n % len(ROOMS)]) for way in WAYS for kind, lines in (("calls", CALLS), ("about", ABOUT)) for n, line in enumerate(lines)]
assert (len(CALLS), len(ABOUT)) == (100, 40), (len(CALLS), len(ABOUT))
if A.dry:
    for way in WAYS:
        print("##", way, ask((way, ABOUT[1], ROOMS[1]))[0])
    raise SystemExit
with concurrent.futures.ThreadPoolExecutor(A.at_once) as pool:
    answers = list(pool.map(ask, [(way, line, room) for way, _, line, room in jobs]))
counts, took, wrong = collections.Counter(), collections.defaultdict(list), collections.defaultdict(list)
for (way, kind, line, _), (word, seconds) in zip(jobs, answers):
    # With no answer the name stands, as in the mind.
    called = word in (WAYS[way][2], "no answer")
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
