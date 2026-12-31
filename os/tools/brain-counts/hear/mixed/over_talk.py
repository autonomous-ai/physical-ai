#!/usr/bin/env python3
"""over-talk20: twenty calls laid right over two people who go on talking, for a real lamp.

    over_talk.py make OUT      the sounds and OUT/over-talk20.json, in the form of soft20 (one sound a case, all by one loudspeaker). macOS, `say` into files; nothing is played
    over_talk.py --test

Ten "Hey Lamp", five "Hi Lamp", five "Hello Lamp", five voices, four calls each. The two others begin 5 s before the call, talk without a gap over 0.3 s and go on for 5 s behind the question; at the lamp the caller is 10 dB louder than they are, speech against speech.
What is asked has one answer, a fact. The others ask nobody for anything a lamp could do.
BARS, before any play (31 Dec 2026, 11:30): the new ear: 16 of 20 taken and answered, at least 6 more than today's on the same evening; of the others' talk at most one line taken.
The "6 more" was set by a count with a wrong model file for today's ear; since 12:16 the PM's bar goes: over this list and soft20 together more calls taken and answered than with today's ear, and not more false ones."""
import sys, os, json, subprocess, tempfile, wave
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import calls_mixed as c
CALLERS = ["Samantha", "Daniel", "Karen", "Moira", "Tessa"]
ASKS = [("Hey", "what is the capital of Norway?"), ("Hi", "how many legs does a spider have?"), ("Hey", "what is seven times eight?"), ("Hello", "which planet is closest to the sun?"),
        ("Hey", "how many days are in March?"), ("Hello", "what is the capital of Italy?"), ("Hey", "what colour do you get from blue and yellow?"), ("Hi", "how many minutes are in an hour?"),
        ("Hey", "which animal is the tallest?"), ("Hi", "what is twelve plus thirty?"), ("Hey", "what is the capital of Egypt?"), ("Hello", "how many strings does a guitar have?"),
        ("Hey", "what is the opposite of heavy?"), ("Hi", "which month comes after June?"), ("Hey", "how many sides does a triangle have?"), ("Hello", "what is the largest ocean?"),
        ("Hey", "what is a hundred minus one?"), ("Hello", "what is the capital of Greece?"), ("Hey", "which metal is rust made of?"), ("Hi", "what do bees make?")]
def callers():
    """each voice says "Hey" twice, "Hi" once and "Hello" once"""
    n = {"Hey": 0, "Hi": 2, "Hello": 4}; W = []
    for h, _ in ASKS: W.append(CALLERS[n[h] % 5]); n[h] += 1
    return W
TALK = [["So we moved the shelves to the back wall on Friday.", "And did they fit next to the window?", "Only after we took one of the boards out again.", "My brother had the same trouble in his kitchen.", "He ended up sawing the whole thing in half.", "Then it stood there crooked for a year.", "Nobody ever noticed, except for my mother.", "She notices everything in that house."],
        ["The train was late again on the way back.", "We stood on the platform for almost an hour.", "Somebody had left a suitcase in the last carriage.", "In the end it was full of old newspapers.", "Then they let all of us on at once.", "I sat next to a man with two cats.", "They slept the whole way to the coast.", "I wish I could sleep like that on a train."],
        ["We planted the tomatoes far too early this year.", "Ours froze in the second week of April.", "The beans came through it without any trouble.", "Next time I'll wait for my neighbour to start.", "He has never lost a single plant.", "He covers them with old curtains at night.", "It looks strange, but it seems to work.", "His whole garden is full of flowered curtains."],
        ["She finished the book in two evenings.", "I'm still stuck somewhere in the middle.", "The part on the ship goes on for ever.", "It gets better once they reach the island.", "Everybody tells me that, and then I fall asleep.", "Read the last chapter first, as my father does.", "He says it saves him a lot of worry.", "That would spoil all of it for me."],
        ["The new bakery opened on the corner yesterday.", "There was a queue right down to the church.", "I only wanted a loaf of brown bread.", "They had sold everything by nine in the morning.", "The old one was never that busy.", "It smelled better there, if you ask me.", "The new people bake with much more salt.", "My daughter already likes it better than the old one."]]
def spoken(v, t, d):
    y = c.say(v, t, d + "/t.wav"); on = np.flatnonzero(np.abs(y) > 60); return y[max(0, on[0] - 1600):on[-1] + 800]      # a tenth of a second before the first sound: a soft H stays
def make(out):
    os.makedirs(out, exist_ok=True); L = []
    with tempfile.TemporaryDirectory() as d:
        for i, (hello, ask) in enumerate(ASKS):
            who = callers()[i]; others = [v for v in CALLERS if v != who]; two = [others[i % 4], others[(i + 2) % 4]]; call = spoken(who, f"{hello} Lamp, {ask}", d); need = 5 * c.RATE + len(call) + 5 * c.RATE; T = TALK[(i + i // 5) % 5]; x, lines, k = np.zeros(0), [], i % 2
            while len(x) < need:
                y = spoken(two[k % 2], T[k % 8], d); y = y * 10 ** ((c.LEVEL - 10 - c.level(y)) / 20); lines.append({"from": round(len(x) / 16), "to": round((len(x) + len(y)) / 16), "voice": two[k % 2], "words": T[k % 8], "role": "others"}); x = np.concatenate([x, y, np.zeros(1600)]); k += 1
            a = 5 * c.RATE; x[a:a + len(call)] += call * 10 ** ((c.LEVEL - c.level(call)) / 20); n = f"over-{i + 1:02d}"; c.put(f"{out}/{n}.wav", x)
            lines.append({"from": round(a / 16) + 100, "to": round((a + len(call)) / 16) - 50, "voice": who, "words": f"{hello} Lamp, {ask}", "role": "person"}); lines.sort(key=lambda l: l["from"])
            L.append({"id": n, "row": "I call it, and it's there", "kind": f"over two who talk on, \"{hello} Lamp\"", "want": "taken and answered; of the others nothing", "voice": who, "wav": os.path.abspath(f"{out}/{n}.wav"), "say": [], "begin": 14, "quiet": 2, "max": 40, "rest": True, "lines": lines})
    json.dump(L, open(f"{out}/over-talk20.json", "w"), indent=1); print(len(L), "cases,", round(sum(l["lines"][-1]["to"] for l in L) / 60000, 1), "min of sound")
def test():
    assert [sum(h == g for h, _ in ASKS) for g in ("Hey", "Hi", "Hello")] == [10, 5, 5]; W = callers(); assert all(W.count(v) == 4 for v in CALLERS)
    assert not any("lamp" in t.lower() for T in TALK for t in T) and all(len({w for w, (h, _) in zip(W, ASKS) if h == g}) == 5 for g in ("Hey", "Hi", "Hello")), [(w, h) for w, (h, _) in zip(W, ASKS)]
    print("ok")
if __name__ == "__main__": test() if sys.argv[1:] == ["--test"] else make(sys.argv[2])
