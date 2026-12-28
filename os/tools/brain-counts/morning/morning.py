#!/usr/bin/env python3
"""The morning's read, calendar and mail in one: does it come when it is due, and is what is missing the fact that it waits by itself? (#13038, 28 Dec)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B os/tools/brain-counts/morning/morning.py [--dry] [--sentence FILE]

31 moments, 20 of them due, each twice in three forms, taken in turn: 186 calls, one at a time, some six minutes.
  two    today's `morning-agenda` and `morning-mail`, as the skills' pages say them
  one    one skill in their place, whose sentence is ONE or the one line in FILE
  waits  `one` with WAITS behind it: what the read does by itself once it is picked (`skills/morning-mail/SKILL.md`)
The question and the other skills' sentences are read from this checkout. A skill whose page is gone is left out.
All moments are invented, with their answers sealed before any was asked (tests-9674). Each has one account linked.
185 is told apart: it was "none" because nothing new had come, which the lamp isn't told.
Bars, for `waits`: due 18 of 20 in each round (36 of 40), and silent about the morning in 18 of 20 where it is not due."""
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[4]
SKILLS = ("comfort-break dusty-air light-out meal-check morning-agenda morning-mail not-feeling-well posture quiet-focus rest-your-eyes "
          "room-humidity room-temperature sip-of-water sit-back stand-up stretch-break stuffy-air tomorrows-plan wind-down").split()
MORNING = ("morning-agenda", "morning-mail")
ONE = ("Reads the person it lives with their morning in one go, as they start their day at the desk: what today's Google Calendar holds "
       "and who their newest mails are from. With only one of the two linked, that one.")
WAITS = " Picked, it waits by itself until they are alone and nobody has spoken for a minute, for up to an hour."
MOST_OUT = 1500


def sentence(name):
    page = ROOT / "skills" / name / "SKILL.md"
    found = page.exists() and re.search(r"(?m)^when: (.+)$", page.read_text())
    return found[1].strip() if found else None


def openings(one):
    prompt = (ROOT / "os/deploy/robots/lamp/thought/fits.md").read_text().strip()
    told = {name: when for name in SKILLS if (when := sentence(name))}
    rest = {name: when for name, when in told.items() if name not in MORNING}
    forms = {"two": told, "one": {**rest, "morning-agenda": one}, "waits": {**rest, "morning-agenda": one + WAITS}}
    return {form: prompt.replace("SKILLS", "\n".join(f"- {name}: {when}" for name, when in sorted(skills.items())))
            for form, skills in forms.items()}


def ask(system, user, used):
    body = {"model": os.environ["TALK"], "reasoning_effort": "low", "temperature": 0.3, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), heads)
    with urllib.request.urlopen(request, timeout=60) as answer:
        reply = json.load(answer)
    for name in used:
        used[name] += (reply.get("usage") or {}).get(name) or 0
    return " ".join((reply["choices"][0]["message"].get("content") or "").split())


def main():
    given = sys.argv[sys.argv.index("--sentence") + 1] if "--sentence" in sys.argv else None
    forms = openings(Path(given).read_text().strip() if given else ONE)
    moments = json.loads(Path(__file__).with_name("moments.json").read_text())
    # What was done today is told by the name it has then.
    named = {form: [case if form == "two" else {**case, "moment": case["moment"].replace("morning-mail", "morning-agenda")}
                    for case in moments] for form in forms}
    jobs = [(n, form, named[form][at]) for n in (1, 2) for at in range(len(moments)) for form in forms]
    if "--dry" in sys.argv:
        for n, form, case in jobs:
            print(json.dumps([n, form, case["id"], forms[form], case["moment"]], ensure_ascii=False))
        return
    used, count, calls = {"prompt_tokens": 0, "completion_tokens": 0}, {}, 0
    try:
        for n, form, case in jobs:
            calls += 1
            try:
                said = ask(forms[form], case["moment"], used)
            except urllib.error.HTTPError as error:
                print("refused:", error.code)  # Ends the count, as every refusal does.
                break
            except (OSError, ValueError, KeyError) as error:
                print(n, form, case["id"], "no answer:", type(error).__name__, flush=True)
                continue
            word = re.match(r"[\W_]*([a-z-]+)", said)
            picked = word[1] if word else "nothing written"
            right = (picked in MORNING) == case["due"]
            kind = "due" if case["due"] else "185" if case["id"] == 185 else "not due"
            row = count.setdefault((form, kind), [0, 0, {}])
            row[0], row[1] = row[0] + right, row[1] + 1
            if not right:
                row[2].setdefault(case["id"], []).append(picked)
            print(n, form, case["id"], "right" if right else "WRONG", said[:230], flush=True)
    finally:
        for (form, kind), (right, of, wrong) in sorted(count.items()):
            print(f"{form} | {kind} | {right} of {of} |", " ".join(f"{i}:{'+'.join(p)}" for i, p in wrong.items()))
        print("USED", calls, "calls", used)


if __name__ == "__main__":
    main()
