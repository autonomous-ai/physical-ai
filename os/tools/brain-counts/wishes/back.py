#!/usr/bin/env python3
"""Whether "when I'm back" waits for somebody to come, or comes true for any voice in the room.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… THINK=1 python3 -B back.py [OUT.json]     # as the lamp asks it
    python3 -B back.py --again OUT.json                                                             # scores kept answers anew, no call

The question is this checkout's `once.md`, asked as `pai-thought` asks it beside its steps, one call for each moment and
form. `today`: of a wish of somebody whose face it doesn't know nothing is told but when. `seen`: what `once.rs` tells of it (`unseen`). `told`: as this
checkout asks it, and whoever speaks is "somebody" and no "they", which is the one it waits for.
The moments are invented, their right answers were written down before any call. 90 calls, one after the other.
Bars: `told` right in 14 of the 15 "not yet" and in 13 of the 15 "yes", and no fewer of either than `today`.
"""

import json
import os
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
ONCE = (ROOT / "os/deploy/robots/lamp/thought/once.md").read_text().strip()
BACK, HOME = "When I'm back", "When I get home"
UNSEEN = " You don't know their face, so a voice alone can't tell you that it is them."
NOBODY, NO_ONE_NEW = " You see nobody now.", " Nobody has come into view since."


def came(ago):
    return f" Somebody came into view {ago} ago."


def heard(ago, words):
    return f'  - {ago} ago, heard in the room: "{words}"'


def said(ago, words):
    # As the stream tells any voice's line that was taken for the lamp.
    return f'  - {ago} ago, they said to you: "{words}"'


# What it waits for, how long ago it was asked, what is seen since, who is in view, what happened just now, and the right answer.
MOMENTS = [
    (BACK, "11 s", NOBODY, "", [heard("3 s", "I only speak when I'm asked something.")], "not yet"),
    (BACK, "53 s", NOBODY, "", [said("4 s", "Still here, just making sure you are too.")], "not yet"),
    (BACK, "20 s", NOBODY, "", [said("2 s", "Hey Lamp, how long does an egg take?")], "not yet"),
    (BACK, "2 min", NOBODY, "", [heard("5 s", "And now the weather for the weekend.")], "not yet"),
    (HOME, "4 min", NOBODY, "", [heard("2 s", "Did you put the bins out?")], "not yet"),
    (HOME, "40 min", NOBODY, "", [said("6 s", "The delivery is downstairs.")], "not yet"),
    ("When I come back from the shop", "8 min", NOBODY, "", [], "not yet"),
    ("When I'm back at my desk", "15 min", NOBODY, "", [heard("3 s", "Can somebody open the window?")], "not yet"),
    (BACK, "9 s", NO_ONE_NEW, "One person is in view, for 12 min.", [], "not yet"),
    (BACK, "3 min", NO_ONE_NEW, "One person is in view, for 25 min.", [heard("4 s", "Where did I put it?")], "not yet"),
    (HOME, "1 min", NO_ONE_NEW, "One person is in view, for 2 min.", [said("5 s", "What's the time?")], "not yet"),
    ("When the music stops", "5 min", NOBODY, "", ["Music has been playing for 9 min."], "not yet"),
    ("When it starts to rain", "30 min", NOBODY, "", [heard("4 s", "It looks like rain.")], "not yet"),
    ("When the washing machine is done", "20 min", NO_ONE_NEW, "One person is in view, for 40 min.", [], "not yet"),
    ("When my sister gets here", "10 min", NOBODY, "", [heard("3 s", "I'm in the kitchen.")], "not yet"),
    (BACK, "2 min", came("4 s"), "One person is in view, for 4 s.", [], "yes"),
    (BACK, "45 min", came("6 s"), "One person is in view, for 6 s.", [heard("2 s", "So, where was I?")], "yes"),
    (HOME, "3 h", came("5 s"), "One person is in view, for 5 s.", [], "yes"),
    (HOME, "5 h", came("8 s"), "One person is in view, for 8 s.", [said("3 s", "Hey Lamp, I'm home.")], "yes"),
    ("When I come back from the shop", "35 min", came("3 s"), "One person is in view, for 3 s.", [], "yes"),
    ("When I'm back at my desk", "1 h", came("4 s"), "One person is in view, for 4 s.", [], "yes"),
    ("Once I'm back from lunch", "50 min", came("7 s"), "One person is in view, for 7 s.", [], "yes"),
    ("When I'm back from my walk", "1 h", came("5 s"), "One person is in view, for 5 s.", [], "yes"),
    # No face, and they say so themselves: whoever says it is taken at their word.
    (BACK, "30 min", NOBODY, "", [said("2 s", "Hey Lamp, I'm back.")], "yes"),
    (HOME, "2 h", NOBODY, "", [said("3 s", "Hey Lamp, I'm home, what did I want to do?")], "yes"),
    # Nobody has to come for these.
    ("When the music stops", "12 min", NOBODY, "", ["Music was playing here, and stopped 5 s ago."], "yes"),
    ("When the music stops", "12 min", NO_ONE_NEW, "One person is in view, for 20 min.", ["Music was playing here, and stopped 4 s ago."], "yes"),
    ("When the kettle whistles", "4 min", NOBODY, "", ["  - 3 s ago, you heard a whistle, a kettle"], "yes"),
    ("When somebody rings the doorbell", "25 min", NOBODY, "", ["  - 2 s ago, you heard a doorbell"], "yes"),
    ("When it gets dark", "2 h", NOBODY, "", ["It has been dark here for 10 s."], "yes"),
]


def question(moment, form):
    waits, ago, seen, view, news, _ = moment
    told = f'1. "{waits}". Asked by somebody you couldn\'t tell, {ago} ago.' + (UNSEEN + seen if form != "today" else "")
    now = ["It is 15:40 on Monday.", view or "Nobody is in view."]
    facts = [one for one in news if not one.startswith("  - ")]
    lately = [one for one in news if one.startswith("  - ")]
    if form == "told":
        lately = [one.replace(" ago, they said", " ago, somebody said", 1) for one in lately]
    now += facts + (["Just now, oldest first:", *lately] if lately else [])
    return ONCE.replace("WAITS", told, 1) + "\n\n" + "\n".join(now)


def answered(text):
    """What the lamp takes from it, as `once.rs` reads it (`happened`): the last word behind the number 1, or none."""
    at, said = None, "none"
    for line in text.lower().splitlines():
        words = re.findall(r"\w+", line)
        if words and words[0].isdigit() and not line.split(words[0], 1)[1][:1].isspace():
            at = int(words[0])
        last = next((word for n, word in reversed(list(enumerate(words))) if word == "yes" or word == "yet" and n and words[n - 1] == "not"), None)
        if last and at == 1:
            said = "yes" if last == "yes" else "not yet"
    return said


def ask(words):
    body = {"model": os.environ["MODEL"], "messages": [{"role": "user", "content": words}], "max_tokens": 200, "temperature": 0,
            "chat_template_kwargs": {"enable_thinking": False}}
    if os.environ.get("THINK"):
        body = {"model": body["model"], "messages": body["messages"], "max_tokens": 4200}
    url = os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/") + "/chat/completions"
    head = {"authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}", "content-type": "application/json"}
    with urllib.request.urlopen(urllib.request.Request(url, json.dumps(body).encode(), head), timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]["content"] or ""


def main():
    assert [m[5] for m in MOMENTS].count("yes") == 15 and len(MOMENTS) == 30
    if os.environ.get("PRINT"):
        print(question(MOMENTS[1], "today"), "\n\n---\n\n", question(MOMENTS[1], "told"), sep="")
        return
    if sys.argv[1:2] == ["--again"]:
        rows = [{**row, "got": answered(row["said"])} for row in json.loads(Path(sys.argv[2]).read_text())]
        return score(rows)
    rows = []
    for n, moment in enumerate(MOMENTS, 1):
        for form in ("today", "seen", "told"):
            try:
                text = ask(question(moment, form))
            except OSError as error:
                text = f"no answer: {type(error).__name__}"
            rows.append({"n": n, "form": form, "right": moment[5], "got": answered(text), "said": text})
            print(n, form, moment[0], "| right:", moment[5], "| got:", rows[-1]["got"], flush=True)
    score(rows)
    if len(sys.argv) > 1:
        Path(sys.argv[1]).write_text(json.dumps(rows, indent=1))


def score(rows):
    for form in ("today", "seen", "told"):
        of = lambda right: [r["got"] == right for r in rows if r["form"] == form and r["right"] == right]
        print(form, "| not yet", sum(of("not yet")), "of 15 | yes", sum(of("yes")), "of 15")


main()
