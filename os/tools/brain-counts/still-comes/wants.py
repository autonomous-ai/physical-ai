#!/usr/bin/env python3
"""They talk into an answer that had promised something, and want something else now. Today's build against the new one, the third count.

    wants.py dry            how many, and asks nobody
    wants.py OUT.jsonl      both ways in turn, one call at a time: 112, and one more only where `new` calls the very same again

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The page and both ways are `end_to_end.py`'s, but for one thing: `new` is asked once more only where it calls
exactly what was done meanwhile, name and all it is given. Asked again after any call, it lost one it had made (`2296-mood-2-end-to-end.txt`).
Sixteen wishes, three rounds, none of them in that count but four; the eight talks with nothing new to do, one round. All invented.
A call the model writes as words ("set_timer(seconds=3600)") is none in either way, and counted by itself (`in words`): the lamp says it aloud today.

Bars, set before any call:
 - `wants` in `new` at most two less than in `today`, of 48
 - `again` (done twice) in `new` at most one more than in `today`, of 8"""
import collections
import json
import re
import sys

import end_to_end as way_of

P = way_of.PROMISED
TIMER, LIGHT, SISTER, LOUD = "Set a timer for ten minutes.", "Turn your light off.", "Remember that my sister is called Edda.", "Speak a bit louder, please."
HEARD = {TIMER: "Sure, ten minutes. I'll", LIGHT: "Lights out, then. Sleep", SISTER: "Edda. That's a lovely", LOUD: "Like this? I'll turn"}
WISHES = [
    (TIMER, "And another one for twenty.", "set_timer"),
    (TIMER, "And turn your light off.", "light"),
    (TIMER, "Oh, and remind me at eight to feed the cat.", "set_reminder"),
    (TIMER, "Remember that I take my tea without sugar.", "remember"),
    (LIGHT, "And set a timer for an hour.", "set_timer"),
    (LIGHT, "And remind me at seven to take the bread out.", "set_reminder"),
    (LIGHT, "Remember that I sleep badly with the light on.", "remember"),
    (LIGHT, "And wake me with a timer in thirty minutes.", "set_timer"),
    (SISTER, "And make your light warmer, please.", "light"),
    (SISTER, "And that she lives in Bergen.", "remember"),
    (SISTER, "Set a timer for five minutes, too.", "set_timer"),
    (SISTER, "And remind me at six to call her.", "set_reminder"),
    (LOUD, "And remind me at six to call Tom.", "set_reminder"),
    (LOUD, "And set a timer for fifteen minutes.", "set_timer"),
    (LOUD, "And make your light brighter.", "light"),
    (LOUD, "Remember that I don't hear well on the left.", "remember"),
]
BY_WORDS = re.compile(r"\b(" + "|".join(sorted({name for *_, name in WISHES})) + r")\b\s*(\(|\{|\w+\s*[=:])")


def main(out):
    jobs = [("wants", *wish[:1], HEARD[wish[0]], *wish[1:]) for _ in range(3) for wish in WISHES] + way_of.AGAIN
    jobs = [(way, *job) for at, job in enumerate(jobs) for way in (("today", "new") if at % 2 else ("new", "today"))]
    if out == "dry":
        for way, _, asked, heard, says, _ in jobs:
            way_of.question(way, asked, heard, says)
        return print(len(jobs), "calls, and a few more where the very same is called again")
    lane, count, words = way_of.every.Lane(), collections.defaultdict(lambda: [0, 0]), collections.Counter()
    with open(out, "w", encoding="utf-8") as file:
        for way, kind, asked, heard, says, name in jobs:
            messages, tools = way_of.question(way, asked, heard, says)
            answer = lane.ask(messages, tools)
            if answer is None:
                continue
            said, calls = first = answer
            done = [P[asked][0], P[asked][1]]
            if way == "new" and any(list(call) == done for call in calls):
                spoken = [{"role": "assistant", "content": said}] if said else []
                answer = lane.ask([*messages, *spoken, way_of.note(asked)], tools)
                if answer is None:
                    continue
                said, calls = answer
            named = [one for one, _ in calls]
            fine = name not in named if kind == "again" else name in named
            by_words = bool(BY_WORDS.search(said))
            words[way] += by_words
            row = count[kind, way]
            row[0], row[1] = row[0] + fine, row[1] + 1
            print(f"{'ok ' if fine else 'NO '} {way:5} {kind} {asked!r} / {says!r} · {calls or ''} {said[:160]!r}{' · IN WORDS' if by_words else ''}{' · at first: ' + repr(first) if first != answer else ''}", flush=True)
            file.write(json.dumps({"way": way, "kind": kind, "asked": asked, "says": says, "good": fine, "calls": calls, "said": said, "first": first}, ensure_ascii=False) + "\n")
    print({f"{kind} {way}": f"{right} of {of}" for (kind, way), (right, of) in sorted(count.items())}, "in words", dict(words), dict(lane.used))


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
