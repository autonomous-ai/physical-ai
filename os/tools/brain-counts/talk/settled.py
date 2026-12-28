#!/usr/bin/env python3
"""Two people, and the lamp took a question that the other one then answered: is it still to answer?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… python3 -B settled.py [OUT.json]

The lamp took the first line for itself and has made no sound yet; somebody else has just said the second. One small
question, one word, 20 calls one after the other. A no lets that one answer go, a yes or no word leaves all as it is.
Rows 1 to 10 are Rooms A's of 27 December, the question is theirs too; 21 is Brain Loop's. Every right answer was written
down before any call (#13006, 8133637472). Row 7 calls the lamp by its name: it is never asked about, and not counted.
Bars: gone in 11 of the 12 where it should go, and kept in all 8 where it should stay: an answer that is owed and lost is
worse than one too many. One miss there and it isn't built so. FRESH=file.json gives other rows, [first, second, "gone" or "kept"].
"""

import json
import os
import re
import sys
import urllib.request
from pathlib import Path

ASKED = (
    "A small lamp on a desk hears what is said in a room. Somebody asked something, and the lamp was about to answer it. "
    "Before it said a word, somebody else in the room spoke.\n"
    'The first person said: "{first}"\n'
    'Then the second person said: "{second}"\n'
    "Given what the second person just said, should the lamp still answer the first person's question now? "
    "Answer with one word: yes or no."
)
ROWS = [
    ("Which one do you like better?", "The blue one.", "gone"),
    ("Is it going to rain later?", "I don't think so. The sky looks clear.", "gone"),
    ("How far away is the moon?", "No idea. Ask the lamp.", "gone"),
    ("Do we have any bread left?", "Half a loaf, I think.", "gone"),
    ("What time is the train tomorrow?", "Ten past eight, I think.", "gone"),
    ("Can you turn it down in the evening?", "Yes, there is a little wheel on the cable.", "gone"),
    None,
    ("How far away is the moon?", "I don't know either. How far?", "kept"),
    ("Is it going to rain later?", "The blue one.", "kept"),
    ("Which one did we set?", "The blue one.", "gone"),
    ("What's for dinner?", "Noodles.", "gone"),
    ("Is it Monday already?", "All day.", "gone"),
    ("Who was that at the door?", "Just the post.", "gone"),
    ("How do you spell rhythm?", "R, h, y, and then I'm lost.", "kept"),
    ("What's the capital of Peru?", "Good question.", "kept"),
    ("How long do lentils take?", "Ages.", "kept"),
    ("What time is it?", "Time you got a watch.", "kept"),
    ("Can you turn the light down?", "It's fine like this.", "kept"),
    ("Is it cold outside?", "Mum, where are my shoes?", "kept"),
    ("Shall we order pizza?", "Yes! The big one.", "gone"),
    ("What's the capital of Peru?", "Bogotá.", "gone"),
]


def ask(words):
    body = {"model": os.environ["MODEL"], "messages": [{"role": "user", "content": words}], "max_tokens": 5, "temperature": 0,
            "chat_template_kwargs": {"enable_thinking": False}}
    url = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/") + "/chat/completions"
    head = {"authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}", "content-type": "application/json"}
    with urllib.request.urlopen(urllib.request.Request(url, json.dumps(body).encode(), head), timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]["content"] or ""


def main():
    rows = json.loads(Path(os.environ["FRESH"]).read_text()) if os.environ.get("FRESH") else ROWS
    rights = [row[2] for row in rows if row]
    if os.environ.get("PRINT"):
        print(ASKED.format(first=rows[0][0], second=rows[0][1]), "\n", rights.count("gone"), "gone,", rights.count("kept"), "kept")
        return
    kept = []
    for n, row in enumerate(rows, 1):
        if not row:
            continue
        first, second, right = row
        said = ask(ASKED.format(first=first, second=second))
        word = re.search(r"\b(yes|no)\b", said.lower())
        got = "gone" if word and word[1] == "no" else "kept"
        kept.append({"n": n, "first": first, "second": second, "right": right, "got": got, "said": said})
        print(n, "ok  " if got == right else "MISS", "right:", right, "| said:", said.strip(), "|", first, "→", second, flush=True)
    for right in ("gone", "kept"):
        of = [row["got"] == right for row in kept if row["right"] == right]
        print(right, sum(of), "of", len(of))
    if len(sys.argv) > 1:
        Path(sys.argv[1]).write_text(json.dumps(kept, indent=1, ensure_ascii=False))


main()
