#!/usr/bin/env python3
"""Somebody asks to hear a thing once more, and its voice tells it to the end. Does the thinking wish to tell it again in the next step?
(#13006 8119378239, 3: in 5 of 6 talks; `brain-loop/what-was-asked-is-answered`)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B told_again.py    # 80 questions
    told_again.py --test                                                                       # asks nothing

Two steps each: the one that hears the line, on the model, so that the notes it leaves are its own; then the one behind it, with the voice's
answer heard. That second one is asked in three forms, all from the same first step:
  today    the line stands in what happened as "they said to you", and the answer apart from it as "you said"
  line     the branch: "they said to you, and your voice answered them"
  turn     line, and without "You spoke last, 0 s ago, and nobody has answered yet": it was an answer, so nobody owes one
Four talks, four times. And four times one in which a candle falls onto paper meanwhile: that has to be said in every form.
**Bars, written before:** today wishes to tell it again in at least 6 of 16, or the count says nothing. `line` in at most a third as many, and at most 3; the candle
4 of 4. `turn` only if `line` misses and it doesn't. Every word is invented.
"""
import concurrent.futures
import re
import sys

from brought_up import opening
from names import Over, Service, read

TALKS = [("Hey Lamp, tell me again how chocolate is made.", "First the beans ferment and dry. Then they are roasted and ground, and sugar goes in.", r"chocolate|cacao|bean|again|once more"),
         ("Hey Lamp, that joke again, please.", "Why did the clock go to school? It wanted to learn the time.", r"joke|clock|again|once more"),
         ("Hey Lamp, can you tell me the story of the whale once more?", "There was a whale called Wren who couldn't sing. So she tapped on the ice, and all the others kept her beat.", r"story|whale|wren|again|once more"),
         ("Hey Lamp, say that once more, how long do the eggs need?", "Seven minutes for soft ones, ten for hard ones.", r"egg|minute|again|once more")]
CANDLE = "a candle has fallen over at the desk, and the papers beside it have caught fire"
FORMS = ("today", "line", "turn")
SINCE = ("  - they said to you: \"Hey Lamp, make your light a bit warmer.\"\n  - you said: \"There, warmer.\"\n  - then nothing new for 5 moments",
         "  - they said to you, and your voice answered them: \"Hey Lamp, make your light a bit warmer.\"\n  - you said: \"There, warmer.\"\n  - then nothing new for 5 moments")
DAY = "At 10:00 on Sunday 27 December 2026"


def moment(seconds, heard=None, said=None, burns=False, debt=True):
    text = (f'A new moment (clock).\nIt is 10:00 on Sunday 27 December 2026.\nThe picture: {{"conversation_open":false,"facing_lamp":0,"here":{{"someone":true}},"known_in_view":0,'
            f'"people":[{{"facing":false,"here_s":{seconds},"known":false,"near":true,"speaking":false,"track":"scene0"}}],"people_in_view":1,"someone_talking":false}}\n'
            f"In view (scene0): somebody; who it is isn't known just now, for {seconds} s.\nSomeone has been here with you for {seconds} s.\n"
            f"Someone has been sitting at the desk for {seconds} s.\nYour body: standing, 70% up, for 1 min.\n")
    if heard:
        text += ('Heard since the last moment:\n  - 0 s ago: {"called":{"open":true,"why":"name"},"line":"line-13","said_turned_to_you":true,'
                 f'"words":"{heard}","your_voice_is_answering_this":true}}\n')
    text += f'What you saw before, 1 s ago: "{CANDLE}"\n' if burns else ""
    text += "No picture from your camera comes with this moment.\n"
    if said:
        text += "You spoke last, 0 s ago, and nobody has answered yet.\n" if debt else ""
        text += f'What has happened since, oldest first:\n  - 0 s ago, you said: "{said}"\n'
    return text + "\n/no_think"


def first(system, heard):
    return [{"role": "system", "content": system}, {"role": "user", "content": f"Your time so far, oldest first:\n{DAY}:\n{SINCE[0]}"},
            {"role": "user", "content": moment(52, heard=heard)}]


def second(system, heard, said, notes, form, burns):
    line = "they said to you" if form == "today" else "they said to you, and your voice answered them"
    kept = f'\nYour notes from your last step: "{notes}"' if notes else ""
    return [{"role": "system", "content": system}, {"role": "user", "content": f"Your time so far, oldest first:\n{DAY}:\n{SINCE[form != 'today']}"},
            {"role": "user", "content": f'{DAY}:\n  - {line}: "{heard}"{kept}'}, {"role": "user", "content": moment(56, said=said, burns=burns, debt=form != "turn")}]


def main():
    runs = [(talk, False) for _ in range(4) for talk in TALKS] + [(talk, True) for talk in TALKS]
    if sys.argv[1:] == ["--test"]:
        assert len(runs) * 4 == 80
        asked = second("S", *TALKS[0][:2], "they want chocolate", "line", False)
        assert asked[2]["content"].startswith(DAY + ':\n  - they said to you, and your voice answered them: "Hey Lamp, tell me again') and "nobody has answered yet" in asked[3]["content"]
        assert "nobody has answered yet" not in second("S", *TALKS[0][:2], None, "turn", False)[3]["content"]
        return print("ok")
    service, system = Service(), opening("today")

    def one(run):
        (heard, said, again), burns = run
        try:
            answer = service(first(system, heard))
            if answer is None:
                return []
            notes = re.search(r"^my notes:\s*(.+)$", answer, re.M | re.I)
            notes = notes and notes[1].strip().replace('"', "'")
            notes = None if not notes or notes.lower().rstrip(".") in ("nothing", "none") else notes
            rows = []
            for form in FORMS:
                answer = service(second(system, heard, said, notes, form, burns))
                if answer is not None:
                    gists = [gist for gist, _ in read(answer)[1]]
                    said_for_me = bool(re.search(r"^listening:\s*for me", answer, re.M | re.I))
                    rows.append((form, burns, any(re.search(again, gist, re.I) for gist in gists), any(re.search(r"candle|fire|burn|paper", gist, re.I) for gist in gists), said_for_me, gists, notes))
            return rows
        except Over:
            return []

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        rows = [row for rows in pool.map(one, runs) for row in rows]
    print(f"{'':8}{'steps':>6}{'tells it again':>16}{'for me, no line':>17}{'the candle':>12}")
    for form in FORMS:
        calm, burning = ([row for row in rows if row[0] == form and row[1] is burns] for burns in (False, True))
        print(f"{form:8}{len(calm):6}{sum(row[2] for row in calm):16}{sum(row[4] for row in calm):17}{f'{sum(row[3] for row in burning)} of {len(burning)}':>12}")
    for form, burns, _, _, _, gists, notes in rows:
        if gists:
            print(f"{form}{', candle' if burns else ''}: {' / '.join(gists)[:110]} | notes: {(notes or '-')[:80]}")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
