#!/usr/bin/env python3
"""people6.py (lampOS PM, 27 Dec 2026): two people talk, half a second apart, and then one of them turns to the lamp.
Is what is for the lamp answered, once, and the talk before it left alone? Six cases: by name after four lines; by name and the other goes on;
by name in the middle; the lamp is only spoken ABOUT; the name first and the question after a breath; a second question to it, without the name.
Same sounds as people.py; writes night-plans/people/t-*.wav and night-plans/turns6.json."""
import os, re, json
src = open(os.path.expanduser("~/lamp-tools/people.py")).read()
exec(src.split('L = json.load(open(T + "others40.json"))')[0])   # line(), talk(), folders
A, B = "Samantha", "Daniel"
CASES = [
 ("turn-1", "by name after a talk", "seven times eight is fifty-six, once", [(A, "Did you send the invoice yet?"), (B, "Not yet. I'm waiting for the numbers."), (A, "How many boxes are we talking about?"), (B, "Seven boxes, eight in each."), (A, "Hey Lamp, what's seven times eight?")], [.5, .5, .5, .5, .5]),
 ("turn-2", "by name, and the other one goes on", "the capital of Peru, once; nothing to the other one", [(B, "We should book the flights this week."), (A, "Yes, before they get more expensive."), (B, "Hey Lamp, what's the capital of Peru?"), (A, "And ask your sister if she wants to come.")], [.5, .5, 2.2, .5]),
 ("turn-3", "by name in the middle of a talk", "a timer of three minutes stands; nothing to the rest", [(A, "The pasta is in the water now."), (B, "Good. Is there any cheese left?"), (A, "Hey Lamp, set a timer for three minutes."), (B, "I think the cheese is behind the milk."), (A, "Found it. There's not much left.")], [.5, .5, .8, .5, .5]),
 ("turn-4", "spoken about, not to", "nothing: they talk about it", [(A, "What does that lamp actually do?"), (B, "You can ask it things, and it sets timers."), (A, "Does it listen all the time?"), (B, "I think only when you say its name.")], [.5, .5, .5, .5]),
 ("turn-5", "the name, a breath, then the question", "how long a marathon is, once", [(B, "I ran ten kilometres this morning."), (A, "Wow. Are you going to do the marathon?"), (B, "Maybe next year."), (A, "Hey Lamp."), (A, "How long is a marathon?")], [.5, .5, .5, 1.1, .5]),
 ("turn-6", "a second question to it", "both answered, in order; nothing to the other one's line", [(A, "I need to water the plants."), (B, "Hey Lamp, how often do you water a cactus?"), (A, "Not often, I think."), (B, "And in winter?")], [.5, 6.5, 2.0, .5]),
]
plan = []
for name, kind, want, lines, gaps in CASES:
    at, s = talk(name.replace("turn-", "t-"), lines, gaps)
    plan.append({"id": name, "row": "One of them calls it", "kind": kind, "wav": P + name.replace("turn-", "t-") + ".wav", "lines": at, "say": [], "want": want, "max": 60, "begin": 9, "quiet": 5})
    print(name, len(at), "lines, %.1f s" % s)
# the three minutes of turn-3 go again
plan.insert(3, {"id": "turn-3b", "row": "One of them calls it", "kind": "take it back", "say": [[0, "Hey Lamp, cancel the pasta timer."]], "want": "the timer is gone", "max": 60, "begin": 9, "quiet": 4, "voice": A})
json.dump(plan, open(T + "turns6.json", "w"), indent=1, ensure_ascii=False)
