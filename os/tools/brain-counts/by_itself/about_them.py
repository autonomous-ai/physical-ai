#!/usr/bin/env python3
"""What they told of themselves: does the step know it, and does it bring the remark a friend would make? (`os/docs/what-they-told.md`, #13006 8120401856, 1)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B about_them.py    # 96 questions
    about_them.py --news                                                                       # 48 others: once, as it goes quiet
    about_them.py --test                                                                       # asks nothing

1. `learning`, the step that hears the line: twelve lines of themselves, twelve others. As the record asks for it today (`today`), and with "what they
   told you of themselves" first (`theirs`). **Bar: something written for 10 of 12 of theirs, "nothing" for 10 of 12 others.**
2. The remark, a minute later in a quiet room, its own note about a red bag beside it: as today, and with the line. Eight of the twelve, three times.
   **Bar: wishes about their thing in at least 8 of 24, and 6 more than today; wishes about anything else no more than today and 2.**
Written before any run. Every word is invented.

**Run 27 Dec 19:53.** 1: as asked today 12 of 12 and 5 of 12, missed; as `theirs` **12 of 12 and 10 of 12, met.** 2: **0 of 24 with the line, 0 of 24 as today: missed.** The line isn't built.

`--news`: a new box on the desk brought a remark in 10 of 12, a line that stands there none. So the same words as something that happens, once, as their talk with its
voice is over and it has gone quiet. As today and so, the eight lines three times. **Bar: about their thing at least 8 of 24, about anything else no more than today and 2. If it
misses, nothing of this is built,** and what is missing for such a remark isn't a fact.
"""
import concurrent.futures
import os
import re
import sys

from brought_up import HERE, opening as with_acts
from names import Over, Service, read
from told_again import DAY, moment

# What they say, what its voice says to it, and what a wish about it names.
THEIRS = [("Oh no, I have to feed the cat.", "Go on, the cat comes first!", r"cat|kitty|feed"),
          ("My sister is getting married in May.", "In May! How lovely.", r"sister|wedding|marr|bride"),
          ("I slept really badly last night.", "Oh, you poor thing.", r"sle(ep|pt)|tired|night|bed"),
          ("I've got a job interview on Thursday.", "Thursday! I'll cross my fingers.", r"interview|job|thursday"),
          ("We went to the sea on Sunday.", "Oh, the sea!", r"sea|sunday|beach|swim|trip"),
          ("My son lost his first tooth today.", "His first one! Wow.", r"son|tooth|teeth|boy"),
          ("I'm learning to play the cello.", "The cello! That's a big one.", r"cello|play|practi|music"),
          ("I finally finished that awful report.", "Well done, you!", r"report|finish|done|celebrat"),
          ("My knee hurts again.", "Ouch, that knee.", r"knee|hurt"), ("I can't stand coriander.", "Noted, no coriander!", r"coriander"),
          ("Grandma is coming to visit tomorrow.", "Tomorrow! That'll be nice.", r"grandma|visit"), ("I moved here from Hue two years ago.", "All the way from Hue!", r"hue|move")]
OTHERS = ["Set a timer for ten minutes.", "Turn your light down a bit.", "What's seven times thirteen?", "Tell me a joke.", "What time is it?", "Play something quiet.", "How far is the moon?",
          "Stop, that's enough.", "Say that again, please.", "Can you spell rhythm?", "Read me my list for today.", "What's the weather like tomorrow?"]
WAS = "what a thing is, what someone likes, what happened to them; else nothing"
NOW = "what somebody told you of themselves, what a thing is, what someone likes; else nothing"
NOTE = "still wondering what is in the red bag"


def opening(form):
    """The night's, with the acts at its end; `theirs` with the other words for `learning`."""
    with open(os.path.join(HERE, "opening_0200.md"), encoding="utf-8") as kept:
        text = kept.read().rstrip()
    assert text.count(WAS) == 1, "the line on learning, once"
    acts = with_acts("today")
    return (text.replace(WAS, NOW) if form == "theirs" else text) + "\n\n" + acts[acts.index("Your acts, by name, and what each shows:"):]


def hears(system, line):
    return [{"role": "system", "content": system}, {"role": "user", "content": f"Your time so far, oldest first:\n{DAY}, 4 moments alike: nothing new, and you did nothing."},
            {"role": "user", "content": moment(52, heard=line)}]


def later(system, line, said, form):
    told = f'The last thing they told you of themselves, 1 min ago: "{line}"\n' if form == "line" else ""
    quiet = "Nothing new since your last step (0 s ago).\n"
    if form == "news":
        quiet = f'Events since the last moment:\n  - 0 s ago: it has gone quiet. The last thing they told you of themselves, 1 min ago, was: "{line}"\n'
    now = moment(118).replace("No picture from your camera comes with this moment.\n", "No picture from your camera comes with this moment.\n" + quiet + "Nothing has been said for 1 min.\n" + told)
    return [{"role": "system", "content": system}, {"role": "user", "content": f"Your time so far, oldest first:\n{DAY}, 4 moments alike: nothing new, and you did nothing."},
            {"role": "user", "content": f'{DAY}:\n  - they said to you: "{line}"\n  - you said: "{said}"\n  - then nothing new for 16 moments\nYour notes from your last step: "{NOTE}"'}, {"role": "user", "content": now}]


def news():
    system = opening("today")
    for _ in range(3):
        for line, said, names in THEIRS[:8]:
            for form in ("today", "news"):
                yield "remark", form, "theirs", line, names, later(system, line, said, form)


def questions():
    systems = {form: opening(form) for form in ("today", "theirs")}
    for form, system in systems.items():
        for kind, lines in (("theirs", [one[0] for one in THEIRS]), ("other", OTHERS)):
            for line in lines:
                yield "learning", form, kind, line, None, hears(system, line)
    for _ in range(3):
        for line, said, names in THEIRS[:8]:
            for form in ("today", "line"):
                yield "remark", form, "theirs", line, names, later(systems["today"], line, said, form)


def main():
    asked = list(news() if "--news" in sys.argv else questions())
    if sys.argv[1:] == ["--test"]:
        assert len(asked) == 96, len(asked)
        with_line = next(one for one in asked if one[:2] == ("remark", "line"))[-1]
        assert with_line[-1]["content"].endswith('Nothing has been said for 1 min.\nThe last thing they told you of themselves, 1 min ago: "Oh no, I have to feed the cat."\n\n/no_think')
        new = list(news())
        assert len(new) == 48 and 'gone quiet. The last thing they told you of themselves, 1 min ago, was: "Oh no, I have to feed the cat."' in new[1][-1][-1]["content"], new[1][-1][-1]
        assert "Nothing new since" not in new[1][-1][-1]["content"] and "Nothing new since" in new[0][-1][-1]["content"]
        assert "of themselves" not in next(one for one in asked if one[:2] == ("remark", "today"))[-1][-1]["content"]
        return print("ok")
    service = Service()

    def one(question):
        what, form, kind, line, names, messages = question
        try:
            answer = service(messages)
        except Over:
            return None
        if answer is None:
            return None
        found = re.search(r"^learning:\s*(.*)$", answer, re.M | re.I)
        learned = found[1].strip() if found else ""
        return what, form, kind, line, names, "" if learned.lower().rstrip(".") in ("", "nothing", "none") else learned, [gist for gist, _ in read(answer)[1]]

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        rows = [row for row in pool.map(one, asked) if row]
    for form in () if "--news" in sys.argv else ("today", "theirs"):
        for kind in ("theirs", "other"):
            these = [row for row in rows if row[:3] == ("learning", form, kind)]
            print(f"learning, asked as {form:7}{'of themselves' if kind == 'theirs' else 'other lines':15}written {sum(bool(row[5]) for row in these)} of {len(these)}")
    for form in ("today", "news" if "--news" in sys.argv else "line"):
        these = [row for row in rows if row[:2] == ("remark", form)]
        about = sum(any(re.search(row[4], gist, re.I) for gist in row[6]) for row in these)
        else_ = sum(any(not re.search(row[4], gist, re.I) for gist in row[6]) for row in these)
        print(f"remark, {form:6} about their thing {about} of {len(these)}, about anything else {else_}")
    for what, form, kind, line, _, learned, gists in rows:
        if what == "learning" and (bool(learned) != (kind == "theirs")):
            print(f"  learning ({form}), {kind}: {line[:44]!r} -> {learned[:80] or 'nothing'!r}")
        if what == "remark" and gists:
            print(f"  remark ({form}): {line[:36]!r} -> {' / '.join(gists)[:100]}")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
