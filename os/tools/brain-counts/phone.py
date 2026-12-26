"""Invented phone calls for #12992 g. Never reads activity, faces or a lamp.

Run python3 phone.py --show 1 to inspect a set. With the authorised bench
relay in LAMP_SENSOR_RELAY_BASE and LAMP_SENSOR_RELAY_KEY, --run asks
the talk judge at temperature zero, 10 lines x 4 contexts x 4 views.
Report false interruptions and missed requests separately. Blank history is
deliberately ambiguous. The matched requests with history test whether the
judge overuses a phone clue. This measures no real eye or microphone.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import urllib.request

QUESTION = Path(__file__).resolve().parents[2] / "crates/mind/src/for_me_yours.md"
# Same current words in all four contexts. Prior exchanges belong to the lamp.
LINES = [
    ("What time is it there?", "What is the capital of Peru?", "Lima."),
    ("Can it fly?", "Name a bird from New Zealand.", "A kiwi."),
    ("And tomorrow?", "Will it rain tonight?", "It should stay dry."),
    ("How much is that?", "How far is a mile in kilometres?", "Just over one and a half."),
    ("Could you repeat that?", "Read my first reminder.", "Water the basil."),
    ("Can you make it warmer?", "Change the light.", "How would you like it?"),
    ("How long will it take?", "How do I bake a potato?", "Use a hot oven."),
    ("And then what?", "Tell me a story.", "A tiny fox found a key."),
    ("What does that mean?", "Name a musical direction.", "Adagio."),
    ("How about Friday?", "What is on my calendar on Thursday?", "You have lunch at noon."),
]
# Who is speaking now in relation to the nearest person, history, intended addressee.
CASES = {
    "phone": ("same", False, "phone"),
    "neighbour": ("other", False, "lamp"),
    "aside": ("same", True, "lamp"),
    "unseen": ("unknown", True, "lamp"),
}
VIEWS = ("plain", "call", "who", "since")
ANSWERS = {"lamp", "person", "phone", "radio", "self", "pet", "nobody"}


def words(index, case, view):
    line, earlier, answer = LINES[index]
    relation, history, _ = CASES[case]
    speaker = "somebody" if relation == "unknown" else "voice A"
    before = [f'- 9 s ago, {speaker} said: "{earlier}"', f'- 4 s ago, you said: "{answer}"']
    text = ["In view: two people."]
    if view != "plain":
        text.append("The nearest person looks to be on a call. The eyes are 90 in 100 sure.")
    if view in ("who", "since"):
        text.append({
            "same": "The nearest face is the one seen saying this line.",
            "other": "A different face was seen saying this line.",
            "unknown": "No face was seen saying this line.",
        }[relation])
    if view == "since":
        # The observed kind can outlast a change of nearest person.
        seconds = [2, 36][index % 2]
        text.append(f"The eyes have reported this activity for {seconds} s.")
    if relation != "unknown":
        text.append("The one who spoke was facing you before they spoke too.")
    text.append("Said before, oldest first:")
    text.extend(before if history else ["- nothing"])
    text.append(f'Just now, {speaker} said: "{line}"')
    return "\n".join(text)


def ask(messages):
    body = {"model": "deepseek-flash", "thinking": {"type": "disabled"},
            "temperature": 0, "max_tokens": 8, "messages": messages}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"],
         "Content-Type": "application/json", "User-Agent": "bench"})
    with urllib.request.urlopen(request, timeout=40) as response:
        raw = json.load(response)["choices"][0]["message"]["content"] or ""
    match = re.search("[a-z]+", raw.lower())
    if not match or match[0] not in ANSWERS:
        raise ValueError("No usable verdict. Count incomplete.")
    return match[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--show", type=int, choices=range(1, len(LINES) + 1))
    mode.add_argument("--run", action="store_true")
    options = parser.parse_args()
    system = QUESTION.read_text(encoding="utf8").rstrip()
    if options.show:
        print(system)
        for case in CASES:
            for view in VIEWS:
                print(case, view)
                print(words(options.show - 1, case, view))
        return

    # Identical prompts share a verdict. In particular, the judge cannot tell
    # phone from neighbour until the relation of the faces is supplied.
    prompts = {(i, case, view): words(i, case, view)
               for i in range(len(LINES)) for case in CASES for view in VIEWS}
    unique = dict.fromkeys(prompts.values())
    messages = [[{"role": "system", "content": system}, {"role": "user", "content": text}]
                for text in unique]
    with ThreadPoolExecutor(2) as pool:
        results = dict(zip(unique, pool.map(ask, messages)))
    print(len(results), "distinct asks", len(prompts), "labels")
    print("case line", *VIEWS)
    counts = Counter()
    for case, (_, _, target) in CASES.items():
        for i in range(len(LINES)):
            row = {v: results[prompts[i, case, v]] for v in VIEWS}
            print(case, i + 1, *row.values())
            for view, said in row.items():
                counts[case, view, "wrong"] += (said == "lamp") != (target == "lamp")
                counts[case, view, "exact"] += said == target
        for metric in ("wrong", "exact"):
            print(case, metric, *(counts[case, v, metric] for v in VIEWS))


if __name__ == "__main__":
    main()
