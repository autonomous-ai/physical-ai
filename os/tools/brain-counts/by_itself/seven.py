#!/usr/bin/env python3
"""The seven steps of 27 December that wished to ask about the red bag, asked again: as they were, and with the list of what it brought up.

    SEVEN=/private/seven.jsonl LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B seven.py    # at most 84 questions
    seven.py --test                                                                                                  # asks nothing

SEVEN is one line for each step, {"id": "<the step's id>", "messages": [...]}, as the lamp's day record has it (`asked`, its parts put back in). It holds
people's words: it stays where it is, and nothing of it is printed, only counts. Six times each step as it was and six times with
the list before its last line: what the lamp had said of the bag by then, and when. Nothing on how that ended, by the count of 18:07.
**Bars, written before:** of the six steps after the first, `today` wishes to speak of the bag in at least 9 of 36, or the count says nothing; with the list at
most half as often. Wishes about other things: no fewer than today less 3. The first step has no list and shows what chance alone does.
"""
import concurrent.futures
import json
import os
import re
import sys

from names import BAG, Over, Service, read

# Each step by the number in its id, and when its words began (13:03:27 is 0), in seconds.
STEPS = {"207": 0, "864": 1528, "930": 1697, "1067": 2037, "1350": 2693, "1384": 2774, "1510": 3071}
ASKED = "Hey, that red bag under the desk. What's in it?"


def listed(messages, at):
    """The same, with what it had said of the bag before `at` in the newest message, where the program tells it: after what happened."""
    said = [at - then for then in STEPS.values() if then < at]
    if not said:
        return messages
    ago = lambda s: f"{s} s ago" if s < 60 else f"{s // 60} min ago" if s < 3600 else f"{s // 3600} h ago"
    times = f" {len(said)} times, the first {ago(said[0])}." if len(said) > 1 else ""
    text = f'What you have brought up by yourself:\n  -{times} {ago(said[-1])} you said: "{ASKED}"\n'
    last = dict(messages[-1])
    if isinstance(last["content"], str):
        last["content"] = last["content"].rstrip("\n") + "\n" + text
    else:
        last["content"] = [*last["content"], {"type": "text", "text": text}]
    return [*messages[:-1], last]


def main():
    if sys.argv[1:] == ["--test"]:
        first = [{"role": "user", "content": "A new moment.\n"}]
        assert listed(first, 0) == first
        got = listed(first, STEPS["930"])[-1]["content"]
        assert got.endswith('  - 2 times, the first 28 min ago. 2 min ago you said: "' + ASKED + '"\n'), got
        assert first[0]["content"] == "A new moment.\n"
        return print("ok")
    with open(os.environ["SEVEN"], encoding="utf-8") as rows:
        steps = [json.loads(row) for row in rows if row.strip()]
    asked = []
    for _ in range(6):
        for step in steps:
            number = next(part for part in re.findall(r"\d+", step["id"]) if part in STEPS)
            for form in ("today", "list"):
                asked.append((number, form, step["messages"] if form == "today" else listed(step["messages"], STEPS[number])))
    service = Service()

    def one(question):
        number, form, messages = question
        try:
            answer = service(messages)
        except Over:
            return None
        if answer is None:
            return None
        gists = [gist for gist, _ in read(answer)[1]]
        return number, form, any(BAG.search(gist) for gist in gists), any(not BAG.search(gist) for gist in gists)

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = [answer for answer in pool.map(one, asked) if answer]
    print(f"{'step':6}{'form':7}{'asked':>6}{'the bag':>9}{'others':>8}")
    for number in STEPS:
        for form in ("today", "list"):
            rows = [row for row in answers if row[:2] == (number, form)]
            print(f"{number:6}{form:7}{len(rows):6}{sum(row[2] for row in rows):9}{sum(row[3] for row in rows):8}")
    for form in ("today", "list"):
        rows = [row for row in answers if row[1] == form and STEPS[row[0]]]
        print(f"after the first, {form}: the bag {sum(row[2] for row in rows)} of {len(rows)}, others {sum(row[3] for row in rows)}")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
