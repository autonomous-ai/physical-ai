"""python3 test_false_calls.py: made-up lines."""
import json, os, tempfile
from false_calls import KINDS, judged, stood, talks

S = 1_000_000
name = lambda s, score: (s * 1000, int(s * S), "name/heard", {"score": score, "ago_ms": 0, "hearing": int(s * S)})
line = lambda start, s, words, final=True, id_=None: (s * 1000, s * S, "hearing/line", {"line": id_ or f"l-{start}", "final": final, "start_us": start * S, "words": words})
says = lambda start, s, open_, settled, why="name": (s * 1000, s * S, "call/verdict", {"line": f"l-{start}", "settled": settled, "called": {"open": open_, "why": why}})

talk = [name(10, 0.97), line(10, 11, "that", False), says(10, 11, True, False), line(10, 15, "that lamp there is new"), says(10, 16, False, True)]
assert judged(talk) == [(11_000, 5.0, 0.97, KINDS[1], False, False, None)]
call = [name(20, 0.92), line(20, 21, None, False), says(20, 21, True, False), line(20, 23, "Hey Lamp, hello"), says(20, 24, True, True)]
assert judged(talk + call)[1] == (21_000, 3.0, 0.92, KINDS[0], True, False, None)
assert judged([line(30, 31, "a", False), says(30, 31, True, False, "touched"), line(30, 32, "a b"), says(30, 33, False, True)]) == [], "a hand is no name"
assert judged([line(40, 42, "hey lamp"), says(40, 43, True, True)]) == [], "never early: nobody was told anything wrong"
assert judged([name(50, 0.9), line(50, 51, "x", False), says(50, 51, True, False), line(50, 52, None), says(50, 53, False, True), says(50, 54, True, True)])[0][1:5] == (2.0, 0.9, KINDS[2], False), "the first settled word counts"
assert judged([name(60, 0.9), line(60, 61, None, False), says(60, 61, True, False), line(60, 62, None), says(60, 63, False, True)])[0][3] == KINDS[3]
back = [name(70, 0.9), line(70, 71, "x", False), says(70, 71, True, False), says(70, 73, False, False), line(70, 78, "x"), says(70, 79, False, True)]
assert judged(back)[0][1] == 2.0, "held until it was taken back, not until it was settled"
on = [name(80, 0.9), line(80, 81, "a", False), says(80, 81, True, False), line(80, 82, "a", False), line(80, 84, "a b", False), line(80, 86, "a b c", False), line(80, 90, "a b c"), says(80, 91, False, True)]
assert judged(on)[0][6] == 5.0, "the first ones are the name's, and the same again are none more"
assert judged(back)[0][5] and not judged(back)[0][4]
after_all = back[:-1] + [says(70, 79, True, True, "for_me")]
assert judged(after_all)[0][4:6] == (True, True), "taken back at a pause, and a call at its end"
other = [name(90, 0.9), line(90, 91, "sorry", False), says(90, 91, True, False), line(90, 95, "Sorry, my thoughts are slow just now. Ask me again in a moment."), says(90, 96, False, True)]
assert judged(other)[0][3] == KINDS[4], "the second lamp's trouble sentence"
assert judged([*other[:3], line(90, 95, "Sorry, can you ask Anna about the train tomorrow?"), other[4]])[0][3] == KINDS[2], "a person who says sorry"
with tempfile.TemporaryDirectory() as folder:
    path = os.path.join(folder, "bus")
    with open(path, "w") as file:
        for at, open_ in ((9_000, False), (10_000, False), (11_000, True), (12_000, True), (21_000, False)):
            head = json.dumps({"topic": "world/state", "at_us": at * 1000})
            file.write(f"{at} {head}" + json.dumps({"room": "busy", "conversation_open": open_, "at_ms": 5}) + "\n")
        file.write(json.dumps({"t": "world/state", "at": 30_000, "b": {"conversation_open": True}}) + "\n")
    changes = list(talks(path))
assert changes == [(9_000, False), (11_000, True), (21_000, False), (30_000, True)], changes
assert (stood(changes, 10_400), stood(changes, 12_000), stood(changes, 22_000), stood(changes, 29_500)) == (10.0, None, None, None)
print("it says what it should")
