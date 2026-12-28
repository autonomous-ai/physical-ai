#!/usr/bin/env python3
"""Is the lamp's name heard worse while its arm moves? namelook72.py FOLDER writes FOLDER/namelook72.json for the lists' runner (#13038, 8134818452; without a dance: 8148804995).

24 calls (eight questions, three voices), each once while it looks around and once with the lamp at rest: 48 cases, 72 "Hey Lamp" with the 24 that
ask it to look, some ten minutes. No dance and no music in it. Both kinds are mixed, in one order for good. `scanning` takes 11 s (the middle of 355, 28 Dec)
and the call comes some 5 s after the asking is over.
Record beside it: mic2/audio, body/joint_states, name/heard, hearing/line, voice/now. Read with moving.py: by how far the joints went as it was
called, not by what the case is called: where the asking wasn't understood, the arm stood still.
Bar, said beforehand: 10 in 100 fewer heard (score 0.5) while it moves."""
import json
import random
import sys

ASKS = ["what day is it?", "how late is it?", "how long does an egg take?", "can you hear me?", "who am I?", "what did I ask you first today?",
        "how far away is the moon?", "how long have I been sitting here?"]
cases = []
for voice in ("Samantha", "Daniel", "Karen"):
    for n, ask in enumerate(ASKS, 1):
        k = {"row": "It hears right", "want": "the name heard, and an answer", "voice": voice}
        cases.append({"id": f"lo-{voice[:3].lower()}-{n}", "kind": "called while it looks around", "say": [[0.8, "Hey Lamp, look around the room, without a word."], [3.5, f"Hey Lamp, {ask}"]],
                      "max": 24, "quiet": 1.6, "begin": 8, "act": True, **k})
        cases.append({"id": f"st-{voice[:3].lower()}-{n}", "kind": "called at rest", "say": [[0.8, f"Hey Lamp, {ask}"]], "max": 14, "quiet": 1.6, "begin": 6, **k})
random.Random(72).shuffle(cases)
json.dump(cases, open(sys.argv[1].rstrip("/") + "/namelook72.json", "w"), indent=0)
print(len(cases), "cases,", sum(len(c["say"]) for c in cases), "calls")
