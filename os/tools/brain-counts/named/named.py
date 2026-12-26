#!/usr/bin/env python3
"""A line that begins with the sound of the lamp's name: did they call it? 100 lines that do and 40 that don't (lines.py), each where it would be said.

    python3 named.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4] [--lines MODULE]

The bar (the PM, #12964, 26 Dec): of 100 calls at most one lost, of 40 others at most four answered. The rounds before: with who is there, whom it knows, whose
voice it was and whether they turned, 7 of 40 were answered, and 15 calls lost (hear-m2, 15:58). Of those 15, seven have no name in their words, four have it
written as another word, and four speak of a lamp or of somebody else, to it. So here, with all those facts:

`all`: as then, by called_by_name.md. `apart`: the same question, and the name apart from the rest: how it was written down, or that it wasn't, and whether
somebody here is called so. `sense`: another question (sense.md), the words whole. `both`: that question, and the name apart.

560 asks. `--lines fresh` takes another file with the same names in it: words nobody tuned on. Python alone; the key comes from a file. With --dry it prints one ask of
each kind and asks nobody."""
import argparse, collections, concurrent.futures, importlib, json, os, re, sys, time, urllib.request

p = argparse.ArgumentParser()
p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model", default="qwen/qwen4-35b-a3b")
p.add_argument("--at-once", type=int, default=4); p.add_argument("--lines", default="lines"); p.add_argument("--dry", action="store_true")
A = p.parse_args()
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
SAID = importlib.import_module(A.lines)
ABOUT, ALONE, CALLS, PLACES = SAID.ABOUT, SAID.ALONE, SAID.CALLS, SAID.PLACES
KEY = open(A.key_file).read().strip() if A.key_file else ""
MIND = os.path.join(HERE, "../../../crates/mind/src")
read = lambda name: open(os.path.join(MIND, name)).read().rstrip()
HEARD = "By the sound of its beginning you are 97 of 100 sure that you heard your name.\n"
OWN, SENSE = read("called_by_name.md"), open(os.path.join(HERE, "sense.md")).read().rstrip()
# The question, and whether the name is told apart from the rest.
WAYS = {"all": (OWN, False), "apart": (OWN, True), "sense": (SENSE, False), "both": (SENSE, True)}
VIEW = ("nobody", "one person", "two people", "3 people")
# How they stood to it, one line after the other: people who call mostly turn to it, others mostly don't, and both do either.
TURNED = {"calls": ("turned to you as they began", "was facing you before they spoke too", "turned to you as they began", "", "is turned away from you"),
          "about": ("is turned away from you", "was facing you before they spoke too", "", "is turned away from you", "turned to you as they began")}


GREETINGS, NAMES = ("hey", "hi", "hello"), ("lamp", "lamb", "lam")


def name_in(line):
    """The word that stands for the name after a greeting, as asked.rs finds it, and what follows it. An empty word: it isn't in the words. None: it is, but not there."""
    words = re.match(r"(?:(?:um|uh|okay|oh),? )*(hey|hi|hello)\W+([\w'’]+)(.*)", line, re.I)
    if words:
        word, rest = words[2], words[3]
        # A greeting followed straight by a sentence has no address in it ("Hey, read me the news").
        if word.lower() in NAMES or not rest.strip() or rest.lstrip()[0] in ",.!?":
            return word, rest.lstrip(" ,.!?")
    if re.search(r"\blam", line, re.I):
        return None
    return "", line


def told(line, place, turned, apart):
    known, faces, before = place[:3]
    text = f"In view: {VIEW[faces]}.\n"
    if turned and faces:
        text += f"The one who spoke {turned}.\n"
    text += f"People you know here: {known}.\nSaid before, oldest first:\n"
    for n, said in enumerate(before):
        who, words = said.split(": ", 1)
        text += f'- {6 + 7 * (len(before) - 1 - n)} s ago, {who if who == "you" else "voice " + who} said: "{words}"\n'
    if not before:
        text += "- nothing\n"
    # In a talk the other one of the two speaks now.
    who = f"voice {'B' if before and before[-1][0] == 'A' else 'A'}"
    found = name_in(line) if apart else None
    if found is None:
        text += f'{HEARD}Just now, {who} said: "{line}"\n'
    else:
        word, rest = found
        if not word:
            text += f'{HEARD}Speech to text left it out.\n'
        elif word.lower() != "lamp":
            somebody = [name for name in known.split(", ") if name.lower() == word.lower()]
            text += f'{HEARD}It is written down as "{word}". ' + (f"Somebody you know here is called {word}.\n" if somebody else "Nobody you know here is called that.\n")
        else:
            text += HEARD
        text += f"Just now, {who} said what sounded like your name" + (f', and then: "{rest}"\n' if rest else ", and nothing more.\n")
    return f"{text}By the sound alone you are 97 of 100 sure that a person spoke just now."


def ask(job):
    way, _, line, place, turned = job
    question, apart = WAYS[way]
    body = {"model": A.model, "temperature": 0, "max_tokens": 8, "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": False},
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": told(line, place, turned, apart)}]}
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
assert (len(CALLS), len(ABOUT), len(jobs)) == (100, 40, 560), (len(CALLS), len(ABOUT), len(jobs))
if A.dry:
    for way in WAYS:
        for n in (100, 101, 11, 23, 90):
            kind, line, place = said[n]
            print("##", way, kind, "|", json.loads(ask((way, kind, line, place, TURNED[kind][n % 5]))[0])["messages"][1]["content"], "\n")
    raise SystemExit
with concurrent.futures.ThreadPoolExecutor(A.at_once) as pool:
    answers = list(pool.map(ask, jobs))
counts, took, wrong = collections.Counter(), collections.defaultdict(list), collections.defaultdict(list)
for (way, kind, line, *_), (word, seconds) in zip(jobs, answers):
    # With no answer the name stands, as in the mind.
    called = word in ("yes", "no answer")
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
