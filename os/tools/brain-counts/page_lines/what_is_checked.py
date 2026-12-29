#!/usr/bin/env python3
"""How much of the thinking's page does `page_lines.py` check, and what stands there that nobody does?

    what_is_checked.py --from 08:02 --to 11:59 {RECORD}
    what_is_checked.py --test

"71 of 100 pages without a wrong line" says something of the lines that are checked and nothing of the rest. This counts, for each kind of line, on how many pages it stood, and
whether anything holds it against a sensor. A kind has a name of its own here; **a line that none fits is counted and never shown**, as a page has people's words on it.
No line is judged right or wrong. What the lamp chose, wished or wrote itself, and what tells it how to answer, are no facts about the room and stand apart.
Rows under a heading (what was heard, what happened) go by their heading."""
import argparse
import collections
import contextlib
import datetime
import io
import json
import pathlib
import re
import sys

import page_lines

CHECKED = {"people_in_view", "facing_lamp", "seen", "touch"}        # by `page_lines.in_the_picture`
IN_PART = {"conversation_open": "only where it says yes", "here": "only that nobody is", "heard": "only how long ago somebody spoke", "air": "only two of its values"}
YES, NO, OWN = "checked", "not checked", "no fact about the room"
KINDS = [
    (r"It is \d|It is \w+ night|It is .* on \w+day", "the time", YES),
    (r"In view \(", "who is in view", YES),
    (r"You see no face now|You have seen no face", "that it sees no face", YES),
    (r"Someone has been here with you|Someone is here with you now", "that somebody is here, for how long", YES),
    (r"Someone has been sitting at the desk", "that somebody sits at the desk, for how long", YES),
    (r"Someone (?:is speaking|has paused|else goes on)", "that somebody is speaking", YES),
    (r"Nothing has been said for", "that nothing has been said", YES),
    (r"Someone last spoke|People have talked here|.*People have talked here since", "how long ago somebody spoke, and to whom", YES),
    (r"Your body: ", "how its body stands", YES),
    (r"Your light now: ", "which light it shows", YES),
    (r"You haven't been able to tell the sounds", "that it can't make out sounds", YES),
    (r"Not working in you now: ", "that a part doesn't work", YES),
    (r"Working in you, but not as it should: ", "that a part isn't as it should be", "only a joint that met resistance"),
    (r"You have the time to yourself: ", "that it has the time to itself, and when it moved", YES),
    (r"Somebody is turned to you or talking with you now", "that somebody is turned to it or talking with it", YES),
    (r"You spoke ", "how long ago it spoke itself", YES),
    (r"What you are doing now: ", "what it is doing", "only that it speaks"),
    (r"The last words here, ", "that its voice spoke for a timer or a skill", NO),
    (r"You have sat the same way for", "for how long it has sat the same way", YES),
    (r"A hand is pushing your body", "that a hand pushes it", NO),
    (r"Somebody last touched you", "how long ago it was touched", YES),
    (r"The hand on your head|A hand is on your head|Somebody is patting|No hand is on|You can't tell now whether a hand", "a hand on it, and when", NO),
    (r"Before your eyes ", "whether it is dark before its eyes, for how long", "only whether"),
    (r"You last saw them|You have not seen them|You saw them ", "what they were last seen doing", NO),
    (r"Of how they sat|In the last .* they sat well", "how they sat", NO),
    (r"Whoever sat at the desk stood up", "where somebody went", NO),
    (r"What you took as said to you", "that a line was nobody's it saw", NO),
    (r"Your eyes (?!: )|The privacy slide is closed|You are muted|You have no picture now", "that its eyes are shut, and why", NO),
    (r"You tried to look again", "that a look failed", NO),
    (r"They are talking with you|They are waiting for you|You are waiting for ", "that a talk goes on, who waits for whom", NO),
    (r"Your voice is answering", "that its voice is answering", NO),
    (r"Somebody is in need", "that somebody is in need", NO),
    (r"Someone told you to wait|It is the quiet night|A person stopped you", "what a person told it to keep to", NO),
    (r"Work of yours under way", "its work under way", NO),
    (r"Asked for and still waiting for its turn", "what waits for its turn", NO),
    (r"Your body is waiting for help|What is wrong with you|Without your body", "that its body needs help", NO),
    (r"A routine due now", "a routine due", NO),
    (r"You have been set up|You are (?:checking for|downloading|checking how|restoring)|An update is preparing", "its first hour, an update", NO),
    (r"Your voice keeps the time|- .* ago, you already announced the timer", "timers", NO),
    (r"Events since the last moment", "what happened just now", NO),
    (r"Heard since the last moment|A line you were told before", "what was heard just now", "only whether it was said to the lamp"),
    (r"What has happened", "what has happened, and how long ago", NO),
    (r"Nothing new since your last|Nothing heard or happened since", "that nothing is new since its last thought, and when that was", "only when that was"),
    (r"(?:Your camera's |Two |\d+ )(?:newest |last )?(?:\d+ )?pictures? ?(?:is|are|from)|No picture from your camera comes", "which pictures come with it", NO),
    (r"Your eyes: on |The last you know they said to you|What you saw |What you have done lately|Notes you asked|Moments you chose|You keep this |You have not yet |You are new here|Your voice keeps the rest|Wish \d|What you asked", "what it saw, did, wished or keeps, by itself", OWN),
    (r"A new moment|You have weighed|Something is new since|For a named task|Anything else you see|They asked you to wake|You haven't heard anyone speak since|In all that time|- talk: wake_again|This once write|\(\d+ more since", "how to answer", OWN),
]
KINDS = [(re.compile(start), name, state) for start, name, state in KINDS]
PICTURE = {"people_in_view", "facing_lamp", "conversation_open", "someone_talking", "talking_to", "known_in_view", "room", "mood", "air", "air_unavailable", "here", "watching_s", "seen", "people",
           "focus", "heard", "news", "touch", "tasks_running", "privacy", "muted", "quiet_hours", "window_left_ms", "country"}


def kinds(page):
    """{(kind, state)} of one page, and how many of its lines no kind fits."""
    out, strange = set(), 0
    for line in page.split("\n"):
        if not line.strip() or line.startswith(("  ", "\t")):
            continue
        if line.startswith("The picture: "):
            try:
                keys = json.loads(line[len("The picture: "):])
            except ValueError:
                keys = {}
            out |= {(f"in the picture: {key if key in PICTURE else 'another'}", YES if key in CHECKED else IN_PART.get(key, NO)) for key in keys}
            continue
        found = next(((name, state) for start, name, state in KINDS if start.match(line)), None)
        out |= {found} if found else set()
        strange += not found
    return out, strange


def show(texts):
    count, state_of, strange, with_strange, facts = collections.Counter(), {}, 0, 0, collections.Counter()
    for text in texts:
        found, others = kinds(text)
        strange += others
        with_strange += bool(others)
        for name, state in found:
            count[name] += 1
            state_of[name] = state
            facts[state] += 1
    told = sum(n for state, n in facts.items() if state != OWN)
    print(f"{len(texts)} pages. Of 100 facts on them {100 * facts[YES] / max(told, 1):.0f} are held against a sensor, {100 * (told - facts[YES] - facts[NO]) / max(told, 1):.0f} in part, "
          f"{100 * facts[NO] / max(told, 1):.0f} by nothing. Lines that no kind fits: {strange}, on {with_strange} pages.\n")
    print("| on the page | pages | of 100 | held against a sensor |\n|---|---:|---:|---|")
    for name, n in sorted(count.items(), key=lambda one: (state_of[one[0]] == OWN, -one[1])):
        print(f"| {name} | {n} | {100 * n / len(texts):.0f} | {state_of[name]} |")


def test():
    page = ('A new moment (clock).\nIt is 09:32 on Tuesday.\nThe picture: {"air":{"co2_ppm":600},"facing_lamp":1,"Anna":2}\nYour body: standing, 80% up, for 2 min.\nYou have sat the same way for 9 min.\n'
            'What has happened since, oldest first:\n  - 4 s ago, Your body: no\nAnna said her door code is 4711.\nYou have weighed all that came, and what you chose stands.')
    found, strange = kinds(page)
    assert strange == 1 and ("how its body stands", YES) in found and ("for how long it has sat the same way", YES) in found and ("in the picture: air", IN_PART["air"]) in found and ("in the picture: another", NO) in found, (found, strange)
    assert len(found) == 8, found
    with contextlib.redirect_stdout(io.StringIO()) as out:
        show([page] * 3)
    assert "Anna" not in out.getvalue() and "4711" not in out.getvalue() and "Of 100 facts on them 57 are held" in out.getvalue(), out.getvalue()
    print("ok")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("record", nargs="?", type=pathlib.Path)
    ask.add_argument("--day", default="2026-12-29")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--test", action="store_true")
    asked = ask.parse_args()
    if asked.test or not asked.record:
        return test()
    at = lambda clock: datetime.datetime.fromisoformat(f"{asked.day}T{clock}:00").replace(tzinfo=page_lines.ZONE).timestamp() * 1000
    mine = [text for when, _, text in page_lines.pages(page_lines.rows([asked.record], "day.*.jsonl*"))[0] if at(asked.since) <= when < at(asked.until)]
    if not mine:
        sys.exit("no page in that time")
    show(mine)


if __name__ == "__main__":
    main()
