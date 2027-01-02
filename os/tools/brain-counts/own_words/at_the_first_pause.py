#!/usr/bin/env python3
"""The lamp is telling something and stands still for a word. At the first pause behind it: does `mind/src/own_words.md` know whether the word was the lamp's own?

    PAI_SENSOR_RELAY_BASE=… PAI_SENSOR_RELAY_KEY=… TALK=… python3 -B at_the_first_pause.py [--lines LINES.jsonl] [--rounds N]
    python3 -B at_the_first_pause.py --test

The mind asks it at every pause already, and a yes isn't told to the voice (#13470, 8300236675, 8300332549). Told, the lamp would go on with its story at once: two seconds sooner where it had
stopped for itself, and over somebody's words where the yes was wrong. `whose_words.py` counted whole lines; here they stand as they are at the first pause, one to five words of them.
60 invented lines and a call of one word each, N rounds (2). LINES are real ones, {"saying", "heard", "asking", "whose": "own" | "person"}: of those only numbers are printed, never a word.

**Bars, set on 2 January before any run** (the first by Builder 4: a hole of two seconds is a smaller fault than talking over somebody)**:** of the lines with a person's words in them at most 1 in 30 taken
for the lamp's own, in each round and among the real ones · of its own 3 in 4 known."""
import argparse
import collections
import concurrent.futures
import json
import sys

import whose_words as W

TELLING = {
    "its own": ("own", [
        ("and in the harbour there lived an old ferryman who", "old ferryman"), ("The fog came in from the sea, and nobody", "the fog came"), ("so she climbed up to the attic, where", "up to the attic"),
        ("It had rained for eleven days, and the river", "11 days."), ("He had a hat with a feather, and every", "hat with a"), ("The bell rang twice, and then", "Twice."), ("and the baker said that bread has", "bread has"),
        ("Far up in the mountains stood a hut with", "up in the mountain stood"), ("The mouse looked at the cheese, and the cheese", "the cheese and the"), ("until the lantern went out, and all at once", "Good."),
        ("They walked through the orchard, past the", "through the orchard"), ("and the clockmaker wound them all, each", "clock maker wound"), ("Nobody had seen the letter since", "seen the letter"),
        ("On the third night the snow began to", "third night"), ("and she whispered to the horse that", "whispered to the horse"), ("The captain counted his crew, and there were", "Captain counted"),
        ("and under the bridge a heron stood so", "Under the bridge."), ("He opened the box, and inside lay", "He opened the."), ("The king wanted a garden with no", "King wanted a"), ("and that is how the village got its", "how the village")]),
    "somebody begins": ("person", [
        ("and in the harbour there lived an old ferryman who", "Wait, what's a"), ("The fog came in from the sea, and nobody", "Can you"), ("so she climbed up to the attic, where", "Did you turn off"), ("It had rained for eleven days, and the river", "I think we"),
        ("He had a hat with a feather, and every", "Hold on a"), ("The bell rang twice, and then", "Is that the"), ("and the baker said that bread has", "Bread. We need"), ("Far up in the mountains stood a hut with", "Have you seen my"),
        ("The mouse looked at the cheese, and the cheese", "Okay, and"), ("until the lantern went out, and all at once", "Mom?"), ("They walked through the orchard, past the", "Not now."), ("and the clockmaker wound them all, each", "What time"),
        ("Nobody had seen the letter since", "Nobody told me"), ("On the third night the snow began to", "Is it going to snow"), ("and she whispered to the horse that", "Louder, I"), ("The captain counted his crew, and there were", "How many"),
        ("and under the bridge a heron stood so", "What's that bird"), ("He opened the box, and inside lay", "Open the"), ("The king wanted a garden with no", "Why no"), ("and that is how the village got its", "And then")]),
    "its own first, then somebody": ("person", [
        ("and in the harbour there lived an old ferryman who", "old ferryman. Wait,"), ("The fog came in from the sea, and nobody", "from the sea. Can you"), ("It had rained for eleven days, and the river", "11 days. That's"),
        ("He had a hat with a feather, and every", "with a feather. Who"), ("The bell rang twice, and then", "rang twice. Hey, is"), ("The mouse looked at the cheese, and the cheese", "at the cheese. I'm hungry"),
        ("They walked through the orchard, past the", "through the orchard. Not so"), ("On the third night the snow began to", "third night. Turn it"), ("The captain counted his crew, and there were", "counted his crew. How many"),
        ("He opened the box, and inside lay", "the box. What was")]),
    "somebody says it after it": ("person", [
        ("and in the harbour there lived an old ferryman who", "A ferryman?"), ("It had rained for eleven days, and the river", "Eleven days?"), ("so she climbed up to the attic, where", "To the attic, yes."), ("The bell rang twice, and then", "Twice?"),
        ("and the baker said that bread has", "Bread has what?"), ("and the clockmaker wound them all, each", "All of them?"), ("On the third night the snow began to", "The third night, okay."), ("and under the bridge a heron stood so", "A heron, right."),
        ("The king wanted a garden with no", "With no what?"), ("The captain counted his crew, and there were", "He counted them?")]),
}


def question(saying, heard, asking=False):
    return f'You were saying: "{saying}"{W.ASKING if asking else ""}\nYour microphone heard: "{heard}"\nAre these your own words, come back?'


def count(name, lines, ask, show):
    """(a person's taken for its own, of, its own known, of): each line is (kind, whose, saying, heard, asking)."""
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        said = list(pool.map(lambda line: ask(W.QUESTION, question(*line[2:])) == "yes", lines))
    its, yes = collections.Counter(line[0] for line in lines), collections.Counter(line[0] for line, one in zip(lines, said) if one)
    print(f"\n{name}\n\n| | lines | taken for its own |\n|---|---:|---:|")
    for kind, of in its.items():
        print(f"| {kind} | {of} | {yes[kind]} |")
    if show:
        wrong = [f"{line[3]!r} ({line[0]})" for line, one in zip(lines, said) if one != (line[1] == "own")]
        print("\nwrong: " + (" · ".join(wrong) or "none"))
    of = lambda whose: [one for line, one in zip(lines, said) if line[1] == whose]  # noqa: E731
    return sum(of("person")), len(of("person")), sum(of("own")), len(of("own"))


def held(taken, persons, known, owns):
    return 30 * taken <= persons and 4 * known >= 3 * owns


def run(lines=None, rounds=2, ask=None):
    made = [(kind, whose, saying, heard, False) for kind, (whose, its) in TELLING.items() for saying, heard in its]
    jobs = [(f"round {at + 1}, invented", made, True) for at in range(rounds)]
    if lines:
        rows = [json.loads(line) for line in open(lines, encoding="utf-8") if line.strip()]
        jobs.append(("real ones", [(f"real, {row['whose']}", row["whose"], row["saying"], row["heard"], bool(row.get("asking"))) for row in rows], False))
    good = []
    for name, its, show in jobs:
        taken, persons, known, owns = count(name, its, ask or plain, show)
        good.append(held(taken, persons, known, owns))
        print(f"\na person's taken for its own: {taken} of {persons} | its own known: {known} of {owns} | {'HELD' if good[-1] else 'MISSED'}")
    print(f"\n**{'HELD' if all(good) else 'MISSED'}**")
    return all(good)


def plain(system, user):
    """`whose_words.ask` without its alarm, which only the first thread of a program may set."""
    import os
    import re
    import urllib.request
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": W.MOST_OUT, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    asks = urllib.request.Request(os.environ["PAI_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "User-Agent": "whose-words-count", "Authorization": f"Bearer {os.environ['PAI_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(asks, timeout=W.FIRST_S) as reply:
        word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def test():
    owns = {heard for _, heard in TELLING["its own"][1]}
    assert sum(len(its) for _, its in TELLING.values()) == 60 and len(owns) == 20
    assert all(len(heard.split()) <= 5 for _, its in TELLING.values() for _, heard in its), "a first pause has few words"
    right = lambda system, user: "yes" if any(f'heard: "{heard}"' in user for heard in owns) else "no"  # noqa: E731
    asked = []
    assert run(ask=lambda system, user: asked.append((system, user)) or right(system, user)) and len(asked) == 120
    assert asked[0][0] == W.QUESTION and 'You were saying: "and in the harbour' in asked[0][1] + asked[1][1] + asked[2][1] + asked[3][1]
    assert not run(rounds=1, ask=lambda *_: "yes") and not run(rounds=1, ask=lambda *_: "no")
    two = iter(range(1000))
    assert not run(rounds=1, ask=lambda system, user: "yes" if right(system, user) == "yes" or next(two) < 2 else "no"), "two of 40 are too many"
    assert held(1, 40, 15, 20) and not held(1, 29, 20, 20) and not held(0, 40, 14, 20)
    print("\ntest: green")


if __name__ == "__main__":
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--lines")
    given.add_argument("--rounds", type=int, default=2)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
    else:
        sys.exit(0 if run(given.lines, given.rounds) else 1)
