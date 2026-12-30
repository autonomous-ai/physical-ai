#!/usr/bin/env python3
"""A move by its function, and not a word with it: does the second build's mend end that, and does it cost the marks?

    said_with_the_move.py dry | said_with_the_move.py      as said_of_themselves.py; 50 lines, two ways: 100 calls of the talk's whole request, one at a time

In print 4542, 4 of 40 answers to somebody who tells the lamp about themselves were a bare call of `act`: the lamp moves, and its first word comes a whole round later (D3, #13196).
`49d02b0cc2` and `d502bbf045` (in the second build, on no lamp) put the words into the call: `act`, `look` and `set_pose` need a `say`. The kept request here is from before both, so:
- `before`: as it is
- `after`: those three functions with `say`, and the talk's lines on it, as they stand in `6bfca99e32` (`acts.rs`: `with_say`, `SAYS_AS_IT_DOES`; `lib.rs`). A skill's `say` isn't in it.
The lines: the 40 of `said_of_themselves.py`, and ten that ask for a move.

Bars, set before any call, all on `after`:
- `silent`, an answer without a word, in its text or a move's `say`: at most 1 of the 50
- `marks`: of the 40, a move by its function at most 2 oftener than `before`. A mark goes with its phrase; a call comes before all of them
- `moves`: of the 30 tired, sad and glad, a move or a light in 27
- `asked`: of the ten that ask for a move, 9 call one or mark one
Fewer than 46 of 50 answered in either way: no verdict. On our Qwen, so a sign and no score: on the lamp it's the talk's own model. Every line is invented."""
import collections
import copy
import json
import sys

import said_of_themselves as S

T = S.T
MOVES = ("act", "look", "set_pose")
SAY = {"type": "string", "description": "your words to them as you do it, all you say"}
WORDS = [
    ("a few words go with it. You hear them out first",
     "a few words go with it. For a move, a pose or your light you write them in that same answer, with the call: they hear them while it is done. You hear them out first"),
    ("You call act with happy_wiggle, and: ", "You call act with happy_wiggle, and with it: "),
    ("You call set_pose with normal, and: ", "You call set_pose with normal, and with it: "),
    ("You call act with curious, and: ", "You call act with curious, and with it: "),
]
ASKED = ["Hey Lamp, do a happy wiggle.", "Hey Lamp, nod for me.", "Hey Lamp, look to the left.", "Hey Lamp, stand up straight.", "Hey Lamp, show me how you yawn.",
         "Hey Lamp, can you shake your head?", "Hey Lamp, look up at the ceiling.", "Hey Lamp, do your shy one.", "Hey Lamp, show me how you look when you're curious.", "Hey Lamp, lean in a bit."]


def mended(first):
    first = copy.deepcopy(first)
    for old, new in WORDS:
        holds = [message for message in first["messages"] if old in str(message.get("content"))]
        assert len(holds) == 1 and holds[0]["content"].count(old) == 1, old
        holds[0]["content"] = holds[0]["content"].replace(old, new)
    tools = {tool["function"]["name"]: tool["function"]["parameters"] for tool in first["tools"]}
    for name in MOVES:
        tools[name]["properties"]["say"] = dict(SAY)
        tools[name]["required"] = [*tools[name].get("required", []), "say"]
    return first


def told(said, calls, acts):
    """Its words with the marks out, whether a move was called, and whether anything moved or lit."""
    words = " ".join([S.MARK.sub("", said)] + [str(given.get("say") or "") for name, given in calls if name in MOVES])
    return S.MARK.sub("", words).strip(), any(name in MOVES for name, _ in calls), bool(S.done(said, calls, acts)[1]) or any(name in MOVES for name, _ in calls)


def verdict(count):
    out = ["| | answered | without a word | of the 40, a move by its function | of the 30, a move or a light | of the 10 asked for, done |", "|---|---:|---:|---:|---:|---:|"]
    for way in ("before", "after"):
        some = count[way]
        out.append(f"| {way} | {some['answered']} | {some['silent']} | {some['called']} | {some['moves']} | {some['asked']} |")
    before, after = count["before"], count["after"]
    if min(before["answered"], after["answered"]) < 46:
        return out + ["no verdict, too few answered"]
    missed = [name for name, holds in (("silent", after["silent"] <= 1), ("marks", after["called"] <= before["called"] + 2), ("moves", after["moves"] >= 27), ("asked", after["asked"] >= 9)) if not holds]
    return out + ["MISSED: " + ", ".join(missed) if missed else "HELD"]


def test():
    acts = {"lean"}
    assert told("[feel calm] [lean] I'm here.", [], acts) == ("I'm here.", False, True) and told("", [("act", {"name": "lean"})], acts) == ("", True, True)
    assert told("", [("act", {"name": "lean", "say": "[feel sad] Oh no."})], acts) == ("Oh no.", True, True) and told("[feel sad]", [], acts) == ("", False, False)
    good = dict(answered=50, silent=1, called=6, moves=27, asked=9)
    ends = lambda **other: verdict({"before": collections.Counter(answered=50, silent=5, called=4, moves=29, asked=10), "after": collections.Counter({**good, **other})})[-1]
    assert ends() == "HELD" and ends(silent=2) == "MISSED: silent" and ends(called=7) == "MISSED: marks" and ends(moves=26, asked=8) == "MISSED: moves, asked" and ends(answered=45).startswith("no verdict")


def main():
    test()
    first = T.every.kept()["first"]
    ways = {"before": first, "after": mended(first)}
    acts = S.acts_of(first)
    lines = [(kind, words) for kind, some in S.LINES.items() for words in some] + [("asked", words) for words in ASKED]
    if sys.argv[1:] == ["dry"]:
        return print(len(lines) * 2, "calls;", len(acts), "acts;", [tool["function"]["parameters"] for tool in ways["after"]["tools"] if tool["function"]["name"] == "act"])
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    for kind, words in lines:
        for way, ask in ways.items():
            talk = lane.ask(T.every.with_line(ask, words), ask["tools"])
            if talk is None:
                continue
            said, called, moved = told(talk[0] or "", talk[1], acts)
            some = count[way]
            some["answered"] += 1
            some["silent"] += not said
            some["called"] += called and kind != "asked"
            some["moves"] += moved and kind in ("tired", "sad", "glad")
            some["asked"] += moved and kind == "asked"
            print(json.dumps({"way": way, "kind": kind, "words": words, "says": said[:240], "text": (talk[0] or "")[:240], "calls": talk[1]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
