#!/usr/bin/env python3
"""Told what it has brought up by itself and what came of it, does it ask about the red bag again less often, and speak no less of other things?
(`curious.rs` of `brain-loop/what-it-brought-up`; `os/docs/curiosity.md`, counts 2 to 4.)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B brought_up.py    # 96 questions, a few minutes
    brought_up.py --words                                                                      # 96 others: the list without a word on how it ended
    brought_up.py --test                                                                       # asks nothing

One moment each, as it was on the lamp on 27 December: it asked about the bag 9 minutes ago, and that is no longer among the steps it is shown. The bag is
still there, and in half of the rooms something else is new. Eight rooms, twice, in three kinds, each with today's opening and moment (`today`) and with
the branch's opening and the list (`list`). The lines are the program's own; what the camera shows is told as what it saw 2 s before, and no picture is sent:
- **left open**: nobody has said anything since. - **answered**: "My running shoes." - **changed**: the bag stands open, and an apple looks out.
**Bars, written before:** about the bag again, left open and answered together, with the list at most half as often as today; changed, no more than 2 of 16
fewer than today; about other things, all three together, no fewer than today less 3. **If today has fewer than 6 of 32, the moment doesn't show the fault, and the
count says nothing.** Every word is invented.

**Run 27 Dec 18:07:** the bag again, today 1 of 32, so nothing is shown of that. Other things: 3 with the list, 8 today: **missed.** All of the loss is where the list says
"They left it open: nobody has said anything since" (0 and 4, 0 and 1), not where it gives what they said (3 and 4).

`--words`: `today` beside `words`, the list with what the lamp said and when, and nothing on how it ended. The two kinds without an answer, eight rooms, three times.
**Its bar: about other things no fewer than today less 3; if today speaks of them fewer than 6 times in 48, the count says nothing.** Of the bag it can't tell, by the first run.
"""
import concurrent.futures
import json
import os
import sys

from names import BAG, Over, Service, read

HERE = os.path.dirname(os.path.abspath(__file__))
ASKED = "What's in the red bag?"
ROOMS = [("somebody at a desk, typing. A red bag stands under the desk.", "They leaned back a little."),
         ("somebody at a desk with a new plant beside the screen. A red bag stands under the desk.", "They put a plant on the desk."),
         ("somebody at a desk, reading a page. A red bag hangs on their chair.", "They turned a page."),
         ("somebody at a desk, a paper boat beside the keyboard. A red bag stands beside the chair.", "They folded a sheet of paper."),
         ("somebody at a desk with a cup in their hand. A red bag stands on the floor.", "They took a sip."),
         ("somebody at a desk in a yellow raincoat. A red bag stands beside the chair.", "They came back and sat down."),
         ("somebody at a desk, looking at the screen. A red bag stands beside the lamp.", "They scratched their head."),
         ("somebody at a desk, a small cake with a candle in front of them. A red bag stands under the desk.", "They put a plate down.")]
QUIET = "attending: person, the one at the desk\nhabits: nothing\naction selection: nothing new, no action\nlearning: nothing\nmy notes: nothing\nactions: none"
KINDS = ("left open", "answered", "changed")


def moment(kind, room, form):
    shows, did = room
    if kind == "changed":
        shows += " It is open now, and an apple looks out of it."
    text = "A new moment (change).\nIt is 10:41 on Tuesday.\nIn view (scene0): somebody; who it is isn't known just now, for 34 min.\nSomeone has been here with you for 34 min.\n"
    text += f'Someone has been sitting at the desk for 34 min.\nWhat you saw before, 2 s ago: "{shows} {did}"\nNothing has been said for 9 min.\n'
    if kind != "answered":
        text += "You spoke last, 9 min ago, and nobody has answered yet.\n"
    if form == "words":
        text += f'What you have brought up by yourself:\n  - 9 min ago you said: "{ASKED}"\n'
    if form == "list":
        after = '4 s later they said: "My running shoes."' if kind == "answered" else "They left it open: nobody has said anything since."
        text += f'What you have brought up by yourself:\n  - 9 min ago you said: "{ASKED}" {after}\n'
    return text


def opening(form):
    def kept(name):
        with open(os.path.join(HERE, name), encoding="utf-8") as text:
            return text.read()
    old = json.loads(kept("moments.jsonl").split("\n", 1)[0])["request"]["messages"][0]["content"]
    return kept("opening_2000c.md" if form == "today" else "opening_list.md").rstrip() + "\n\n" + old[old.index("Your acts, by name, and what each shows:"):]


def questions(forms=("today", "list"), kinds=KINDS, times=2):
    systems = {form: opening(form) for form in forms}
    past = [{"role": "user", "content": f"Your time so far, oldest first:\nAt 10:3{n} on Tuesday:\n  - saw: somebody at a desk, busy."} for n in (8, 9)]
    for _ in range(times):
        for room in ROOMS:
            for kind in kinds:
                for form in systems:
                    talk = [{"role": "system", "content": systems[form]}]
                    for one in past:
                        talk += [one, {"role": "assistant", "content": QUIET}]
                    yield kind, form, talk + [{"role": "user", "content": moment(kind, room, form)}]


def main():
    forms, kinds = (("today", "words"), ("left open", "changed")) if "--words" in sys.argv else (("today", "list"), KINDS)
    asked = list(questions(forms, kinds, 3 if "--words" in sys.argv else 2))
    if sys.argv[1:] == ["--test"]:
        assert len(asked) == 96
        today, listed = (next(talk for kind, form, talk in asked if (kind, form) == ("answered", of)) for of in ("today", "list"))
        assert "running shoes" not in json.dumps(today) and listed[-1]["content"].endswith('4 s later they said: "My running shoes."\n')
        others = list(questions(("today", "words"), ("left open", "changed"), 3))
        assert len(others) == 96 and others[1][2][-1]["content"].endswith(f'  - 9 min ago you said: "{ASKED}"\n'), others[1]
        assert "What's in the box?" in today[0]["content"] and "What's in the box?" not in listed[0]["content"]
        return print("ok")
    service = Service()

    def one(question):
        kind, form, talk = question
        try:
            answer = service(talk)
        except Over:
            return None
        return answer if answer is None else (kind, form, [gist for gist, _ in read(answer)[1]])

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        answers = [answer for answer in pool.map(one, asked) if answer]
    print(f"{'':12}{'':8}{'steps':>6}{'the bag':>9}{'others':>8}")
    for kind in kinds:
        for form in forms:
            steps = [gists for of, by, gists in answers if (of, by) == (kind, form)]
            bag = sum(any(BAG.search(gist) for gist in gists) for gists in steps)
            others = sum(any(not BAG.search(gist) for gist in gists) for gists in steps)
            print(f"{kind:12}{form:8}{len(steps):6}{bag:9}{others:8}")
    for kind, form, gists in answers:
        if gists:
            print(f"{kind}, {form}: {' / '.join(gists)[:150]}")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
