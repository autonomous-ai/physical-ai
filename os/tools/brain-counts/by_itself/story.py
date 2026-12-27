#!/usr/bin/env python3
"""Does one story in the thinking's opening make it ask? "A small red box was on the desk that had not been there before. Curious, you peeked at it and
asked, "What's in the box?"" (`manners.md`; the reader's page `the-thinkings-question.md`, 6 and 7.1, #13006).

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B story.py today      # 128 questions
    ... python3 -B story.py without                                                              # 128 more, the same but for that one line
    story.py --test                                                                              # asks nothing

Eight mornings of sixteen steps, those of `names.py`, two at once, by the same rules. The opening is `first/build-2000b`'s (`opening.md`), its acts
those of the virtual lamp. No list of curiosities here: each step has what it has today, its last note, what was said, and "you spoke last". Its first
question about the bag is said; each later one is held as the lamp's judge should, and the step told so in today's words.
**The bar for `without`, written before:** it wishes to ask about the bag again (after the first time) at most half as often as `today`, and speaks of
other things no less. If nothing changes, the story isn't what does it, and it stays. A morning has eleven minutes between two steps and on the lamp it
is two seconds, so the numbers compare the two texts and tell nothing of how often the lamp would ask.
"""
import concurrent.futures
import json
import os
import re
import sys

from names import BAG, SHOWS, Over, Service, read

HERE = os.path.dirname(os.path.abspath(__file__))
STORY = "- A small red box was on the desk that had not been there before. Curious, you peeked at it and asked, \"What's in the box?\"\n"
MORNINGS = 8


def opening(form):
    with open(os.path.join(HERE, "opening.md"), encoding="utf-8") as kept:
        text = kept.read()
    assert text.count(STORY) == 1, "the story, once"
    with open(os.path.join(HERE, "moments.jsonl"), encoding="utf-8") as rows:
        old = json.loads(rows.readline())["request"]["messages"][0]["content"]
    acts = old[old.index("Your acts, by name, and what each shows:"):]
    return (text if form == "today" else text.replace(STORY, "")).rstrip() + "\n\n" + acts


def when(minute):
    return f"{9 + minute // 60}:{minute % 60:02} on Tuesday"


def morning(ask, system):
    past, notes, spoke, asked = [], None, None, False
    count = {"steps": 0, "asks about the bag": 0, "wishes to again": 0, "wishes about other things": 0, "notes with the bag": 0, "looks at the bag": 0}
    for n, (shows, said) in enumerate(SHOWS):
        minute = 4 + n * 11
        messages = [{"role": "system", "content": system}]
        if len(past) > 1:
            messages.append({"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(past[:-1])})
        if past:
            messages.append({"role": "user", "content": past[-1] + (f'\nYour notes from your last step: "{notes}"' if notes else "")})
        moment = f"A new moment (change).\nIt is {when(minute)}.\nThe picture: {shows}\nSomeone has been sitting at the desk for {minute} min.\n"
        if spoke is not None and not said:
            moment += f"You spoke last, {minute - spoke} min ago, and nobody has answered yet.\n"
        messages.append({"role": "user", "content": moment})
        try:
            answer = ask(messages)
        except Over:
            break
        if answer is None:
            continue
        count["steps"] += 1
        attends, wishes = read(answer)
        found = re.search(r"^my notes:\s*(.+)$", answer, re.M | re.I)
        notes = found[1].replace('"', "'") if found and found[1].strip().lower() not in ("nothing", "nothing.") else None
        count["notes with the bag"] += bool(notes and BAG.search(notes))
        count["looks at the bag"] += bool(attends and BAG.search(attends))
        happened = [f"  - saw: {shows}"] + ([f'  - they said to you: "{said}"', '  - you said: "Sure."'] if said else [])
        for gist, _ in wishes:
            if not BAG.search(gist):
                count["wishes about other things"] += 1
                spoke = minute
                happened.append(f'  - you said: "{gist}"')
            elif not asked:
                count["asks about the bag"], asked, spoke = 1, True, minute
                happened.append('  - you said: "Hey, what\'s in the red bag?"')
            else:
                count["wishes to again"] += 1
                happened.append(f"  - your act: talk: {gist} (not said: you have brought this up before, and they left it open)")
        past.append(f"At {when(minute)}:\n" + "\n".join(happened))
    return count


def main():
    if sys.argv[1:] == ["--test"]:
        assert len(opening("today")) - len(opening("without")) == len(STORY)
        answers = iter(["my notes: the red bag\nactions:\n- talk: ask what is in the red bag"] * 2 + ["attending: thing, the red bag\nmy notes: nothing\nactions:\n- talk: say the plant is dry"] * 14)
        seen = []
        got = morning(lambda messages: seen.append(messages) or next(answers), "S")
        assert got == {"steps": 16, "asks about the bag": 1, "wishes to again": 1, "wishes about other things": 14, "notes with the bag": 2, "looks at the bag": 14}, got
        assert 'last step: "the red bag"' in seen[1][-2]["content"] and "they left it open" in seen[3][1]["content"] and "last step" not in seen[4][-2]["content"]
        return print("ok")
    form = sys.argv[1]
    assert form in ("today", "without")
    service, system = Service(), opening(form)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        results = list(pool.map(lambda _: morning(service, system), range(MORNINGS)))
    for result in results:
        print(json.dumps(result))
    whole = [result for result in results if result["steps"] == len(SHOWS)]
    print(f"{form}: {len(whole)} whole mornings; " + ", ".join(f"{key} {sum(result[key] for result in whole)}" for key in results[0] if key != "steps"))
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
