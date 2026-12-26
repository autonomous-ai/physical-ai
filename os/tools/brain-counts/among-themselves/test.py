"""python3 test.py: both counts against rows made by hand, with no model."""
import glob

import before, loop, real, short, then, wordings


def verdict(at, line, why=None):
    return {"at": at, "t": "call/verdict", "b": {"line": line, "settled": True, "called": {"open": bool(why), **({"why": why} if why else {})}}}


def lamp(at, answers=None):
    return {"at": at, "t": "voice/line", "b": {"by": "lamp", "text": "x", **({"answers": answers} if answers else {})}}


found, _, ago = before.count([verdict(1_000, "l1", "name"), lamp(2_000, "l1"), verdict(9_000, "l2", "for_me"), lamp(10_000, "l2"),
                              verdict(12_000, "l3", "for_me"), verdict(12_100, "l3", "for_me"), verdict(14_000, "l4"), lamp(15_000), verdict(20_000, "l5")])
assert dict(found) == {("called", "taken"): 1, ("guessed", "taken"): 1, ("guessed", "left"): 1, ("own", "left"): 1}, found
assert ago["called", "taken"] == [7.0], ago

# The judge takes the second line alone: its answer stands before the third, and is told for what it was.
_, _, start, lines = list(loop.plays())[0]
seen = []
said_to = loop.play("why_to", start, lines, lambda text: seen.append(text) or ("lamp" if len(seen) == 2 else "person"))
assert said_to == ["person", "lamp", "person", "person", "person"]
assert seen[1].count("you said") == 1 and seen[2].count("you said") == 2
assert seen[2].count("Nobody had called you") == 1 and seen[2].count("for somebody else") == 1, seen[2]
seen.clear()
loop.play("today", start, lines, lambda text: seen.append(text) or "lamp")
assert "(" not in seen[-1].replace("(s)", ""), seen[-1]
# What nobody can know isn't told: of the caller's own words never that it wasn't they.
for row in short.ROWS:
    assert "unlike" not in short.told("today", row, short.OTHER, True) and "voice A said" in short.told("ears", row, short.OWN, False)
# A real run: called by its name, answered; a line left alone; then one taken. Of that one: what it was told, and what it wasn't.
S = 1_000_000
entries = [{"n": 1, "at_us": 1 * S, "ref": "l1", "heard": {"words": "Hey Lamp, hello", "called": {"open": True, "why": "name"}, "sound": {"voice": 7}}},
           {"n": 2, "at_us": 3 * S, "ref": "a1", "said": {"text": "Hi.", "answers": "l1"}},
           {"n": 3, "at_us": 9 * S, "ref": "l2", "heard": {"words": "SECRET one", "sound": {"voice": 8}}}, {"n": 4, "at_us": 10 * S, "ref": "l2", "judged": {"open": False}}]
rows = [(1, "world/state", {"signals": {"camera": True, "faces": {"it": {"faces": {"faces": []}}}}, "happened": {"entries": entries}}),
        (2, "hearing/line", {"line": "l3", "final": True, "words": "SECRET two", "person_sure": 97, "sound": {"voice": 8}}),
        (3, "call/verdict", {"line": "l3", "settled": True, "called": {"open": True, "why": "for_me"}, "at_us": 14 * S})]
(one,) = real.lines_of(rows)
so = dict(real.facts(*one, {"l2": "Person"}))
assert so["in view"] == "0" and so["* it had last spoken for"] == "name" and so["* the line before was"] == "left alone", so
assert so["* its own word of the line before"] == "Person" and so["* this voice, till then"] == "only spoke to others", so
assert "SECRET" not in str(so)
text = real.told_text("to", *one, {"l2": "Person"})
assert text.startswith("In view: nobody.\nSaid before, oldest first:\n- 13 s ago, voice A said:") and "(You took that to be said to another person.)" in text, text
assert "(" not in real.told_text("today", *one, {})
# Line a is taken and b begins before the lamp speaks; c is taken and the lamp speaks first.
turn = lambda at, line: (at, "hearing/turn", {"line": line, "state": "speaking"})
yes = lambda at, line: (at, "call/verdict", {"line": line, "settled": True, "called": {"open": True, "why": "for_me"}})
rows = [turn(100, "a"), yes(1500, "a"), yes(1600, "a"), turn(1800, "b"), (2600, "voice/state", {"state": "speaking"}), turn(20_000, "c"), yes(21_000, "c"), (22_000, "voice/state", {"state": "speaking"}), turn(23_000, "d")]
assert then.before_its_words(rows) == (2, 1), then.before_its_words(rows)
# A line taken is taken back by what follows it; the last of a pair has nothing after it.
_, _, start, lines = list(loop.plays())[0]
found = then.pairs(lambda text: "person" if "Right after that" in text else "lamp", "then")((start, lines))
assert [word for _, word in found] == ["person"] * 4 + ["lamp"], found
# Every wording has the two sentences the program changes, and none of the lines it is tried on.
tried = [line for lines in wordings.FOLLOW.values() for *_, line in lines] + [line for _, _, _, lines in loop.plays() for _, line, _ in lines]
files = glob.glob("wordings/*.md")
assert len(files) == 4
for path in files:
    text = loop.question(path)
    assert "or whether anybody said it at all." in text and "or nobody when no person said it." in text, path
    assert not [line for line in tried if len(line.split()) > 2 and line.strip(".?!").lower() in text.lower()], path
assert wordings.follow(None, None, "Hm?", True).startswith("In view: nobody.\nSaid before, oldest first:\n- nothing")
print("ok")
