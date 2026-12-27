"""Paired, invented moments for #13006. No input from the lamp.
--check builds all 24 questions offline. --run asks the team's Qwen, one call at a time.
Only the source of the earlier note changes. Read the actions to judge the event.
--event runs the same 12 confirmed cases, changing only what the note action does.
"""
import argparse
import json
import os
from pathlib import Path
import re
import urllib.request


LAMP = Path(__file__).resolve().parents[3] / "deploy/robots/lamp"
# An event already written down, its continuing aftermath and a distinct recurrence.
EVENTS = [
    ("A bird hit the window.", "The bird is still on the sill.", "A second bird just hit the window."),
    ("A vase fell off the shelf.", "The pieces are still on the floor.", "Another vase just fell off the shelf."),
    ("The power went out.", "The lights are still out.", "The lights came back on and the power went out again."),
    ("A parcel arrived.", "The unopened parcel is still by the door.", "A courier just delivered a second parcel."),
    ("The cat knocked a cup over.", "The cup is still on its side.", "The cat just knocked another cup over."),
    ("The first egg hatched.", "The chick is still in the nest.", "Another egg just hatched."),
]


def opening():
    parts = [(LAMP / "thought" / f"{name}.md").read_text() for name in ("character", "steps", "manners", "record")]
    return parts[0] + "\n".join(parts[1:])


def questions(event=False):
    system = opening()
    if event:
        old = "what happened today, for your page of this day."
        assert system.count(old) == 1
        system = system.replace(old, "each note adds a new event to today’s page, with its own time. "
                               "The same thing happening again is a new event.")
    for n, (before, still, next_one) in enumerate(EVENTS, 1):
        for case, view in (("same", still), ("again", next_one)):
            history = f'At 9:00 AM:\n  - {before}\nYour notes from your last step: "{before}"'
            cause = "clock" if case == "same" else "change"
            moment = f"A new moment ({cause}).\nIt is 9:01 AM.\nThe picture: {view}\nNobody is here.\n"
            for variant, heading in (("asked", "Notes you asked to be kept in the last 10 minutes"),
                                     ("page", "Already on your page for today")):
                if event and variant != "page":
                    continue
                yield n, case, "event" if event else variant, [
                    {"role": "system", "content": system},
                    {"role": "user", "content": history},
                    {"role": "user", "content": moment + f'{heading}:\n  - 1 minute ago: "{before}"\n'},
                ]


def completion(messages):
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines()
                          if line.startswith("pai-thought "))
    model = os.environ.get("MODEL") or os.environ.get("TALK") or model
    base = os.environ.get("LAMP_SENSOR_RELAY_BASE") or os.environ.get("URL") or base
    key = os.environ.get("LAMP_SENSOR_RELAY_KEY") or os.environ["KEY"]
    body = dict(model=model, messages=messages, temperature=0.3, reasoning_effort="none", stream=False)
    req = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(),
                                 {"Authorization": "Bearer " + key, "Content-Type": "application/json",
                                  "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(req, timeout=45) as response:
        text = json.load(response)["choices"][0]["message"]["content"]
    return text


def ask(messages):
    text = completion(messages)
    actions = re.split(r"(?im)^\s*actions\s*:", text, maxsplit=1)
    return actions[1].strip() if len(actions) == 2 else ""


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--run", action="store_true")
    parser.add_argument("--event", action="store_true")
    args = parser.parse_args()
    cases = list(questions(args.event))
    if args.check:
        print(len(cases), "questions, no calls")
    else:
        failed = 0
        for n, case, variant, messages in cases:
            try:
                actions = ask(messages)
            except (OSError, ValueError, IndexError, TypeError):
                actions = ""
            failed += not actions
            print(n, case, variant, json.dumps(actions or "UNREAD"), flush=True)
        print("unread", failed, "of", len(cases))
        raise SystemExit(int(bool(failed)))
