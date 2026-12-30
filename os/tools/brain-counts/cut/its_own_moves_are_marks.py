#!/usr/bin/env python3
"""The second round of said_with_the_move.py: a move of its own comes with its phrase again, and no answer is without a word.

    its_own_moves_are_marks.py dry | its_own_moves_are_marks.py      80 lines: 220 calls of the talk's whole request, one at a time

Print 4546: with its words in the call no answer was without one, 6 of 50 before; but 12 of 40 called `act` where they'd marked, so the lamp leans and then speaks.
Why, by the texts: the marks say "What you say your body does, its mark does", and `act` says "On your own, nod for yes, headshake for no". Two doors for a move of its own; the one that takes words won.
- `build`: `6bfca99e32` as it is, with today's short texts of `act` and `set_pose` (the kept request is from before them). On the 60 that tell of themselves
- `mark`:  `act` says that a move of its own is a mark in its words, and no more that it does one by itself
- `both`:  that, and its `say` is told as the words that go with what they asked for
Lines: the 40 and the ten of the first round, and 30 new ones, 20 and 10, which no wording was made by.

Bars, set before any call, each for `mark` and for `both`:
- `silent`: without a word at most 1 of 80 · `marks`: by a function at most 3 of the 60 (the two prints without the mend: 4 and 0 of 40), and at most 1 of the 20 new
- `moves`: of the 45 tired, sad and glad, a move or a light in 41 · `asked`: of the 20 that ask for a move, 18 done
    its_own_moves_are_marks.py again      `build` and `mark` once more over the 45 alone, no word changed: 90 calls (the PM on #13270, 8226438942)
Print 4550: `mark` held all but `moves`, 39 of 45; `build` had 42. The bar is the sum of both rounds, 82 of 90, set before the second. No third.
`build` under 6 of 60 by a function: the fault isn't here, no verdict. Fewer than 74 of 80 (55 of 60) answered: no verdict. Both hold: `mark`, the smaller one.
On our Qwen, so a sign and no score. Every line is invented."""
import collections
import copy
import json
import sys

import said_of_themselves as S
import said_with_the_move as W

T = S.T
ACT = "Do one of your acts, as named above: the one they ask for, or the nearest. "
TODAY = {"act": ACT + "On your own, nod for yes, headshake for no.",
         "set_pose": 'How tall you stand, when asked. normal is your full height, 100%: "stand up", "stand tall". "Back to normal" is this while you are under 100%.'}
MARK = ACT + 'What your body does of its own accord is a mark in your words and goes with its phrase: "[nod] Yeah."'
SAY = "the few words that go with what they asked you to do"
NEW = {
    "tired": ["Hey Lamp, I've been on my feet since six.", "Hey Lamp, my eyes hurt from the screen.", "Hey Lamp, that was the longest meeting ever.", "Hey Lamp, I think I'm getting a cold.", "Hey Lamp, I'm home at last."],
    "sad": ["Hey Lamp, I lost my grandfather's watch.", "Hey Lamp, my boss shouted at me today.", "Hey Lamp, my cat is ill.", "Hey Lamp, my son didn't call on my birthday.", "Hey Lamp, I failed my driving test again."],
    "glad": ["Hey Lamp, they gave me the job!", "Hey Lamp, my daughter took her first steps!", "Hey Lamp, we won the match!", "Hey Lamp, I finally beat my brother at chess.", "Hey Lamp, my parcel is here at last!"],
    "told": ["Hey Lamp, I'm having tea.", "Hey Lamp, my neighbour has a new car.", "Hey Lamp, I cut my hair.", "Hey Lamp, I'm sorting my old photos.", "Hey Lamp, there's a market on our street today."],
}
NEW_ASKED = ["Hey Lamp, laugh for me.", "Hey Lamp, sit down.", "Hey Lamp, look to the right.", "Hey Lamp, do a little dance.", "Hey Lamp, show me how you sigh.", "Hey Lamp, get lower.", "Hey Lamp, look down at the desk.", "Hey Lamp, stretch a bit.", "Hey Lamp, tilt your head.", "Hey Lamp, do you know how to peek?"]


def ways(first):
    build = W.mended(first)
    tools = {tool["function"]["name"]: tool["function"] for tool in build["tools"]}
    for name, text in TODAY.items():
        tools[name]["description"] = text
    mark = copy.deepcopy(build)
    next(tool["function"] for tool in mark["tools"] if tool["function"]["name"] == "act")["description"] = MARK
    both = copy.deepcopy(mark)
    for tool in both["tools"]:
        if tool["function"]["name"] in W.MOVES:
            tool["function"]["parameters"]["properties"]["say"]["description"] = SAY
    return {"build": build, "mark": mark, "both": both}


FIRST = {"build": 42, "mark": 39}


def again(count):
    out = ["| | answered now | a move or a light, now | before | together, of 90 | by its function, now |", "|---|---:|---:|---:|---:|---:|"]
    out += [f"| {way} | {count[way]['answered']} | {count[way]['moves']} | {FIRST[way]} | {FIRST[way] + count[way]['moves']} | {count[way]['called']} |" for way in FIRST]
    if count["mark"]["answered"] < 45:
        return out + ["no verdict, not all 45 answered"]
    return out + [f"{'HELD' if FIRST['mark'] + count['mark']['moves'] >= 82 else 'MISSED'}: `mark`, bar 82 of 90"]


def lines():
    old = [(kind, words, False) for kind, some in S.LINES.items() for words in some] + [("asked", words, False) for words in W.ASKED]
    return old + [(kind, words, True) for kind, some in NEW.items() for words in some] + [("asked", words, True) for words in NEW_ASKED]


def verdict(count):
    out = ["| | answered | without a word | a move by its function, of the 60 | of the 20 new ones | a move or a light, of the 45 | asked for and done, of the 20 |", "|---|---:|---:|---:|---:|---:|---:|"]
    for way in ("build", "mark", "both"):
        some = count[way]
        out.append(f"| {way} | {some['answered']} | {some['silent']} | {some['called']} | {some['new']} | {some['moves']} | {some['asked'] if way != 'build' else '-'} |")
    if count["build"]["answered"] < 55 or min(count["mark"]["answered"], count["both"]["answered"]) < 74:
        return out + ["no verdict, too few answered"]
    if count["build"]["called"] < 6:
        return out + ["no verdict, the fault isn't in `build`"]
    held = []
    for way in ("mark", "both"):
        some = count[way]
        missed = [name for name, holds in (("silent", some["silent"] <= 1), ("marks", some["called"] <= 3 and some["new"] <= 1), ("moves", some["moves"] >= 41), ("asked", some["asked"] >= 18)) if not holds]
        out.append(f"{way}: " + ("MISSED: " + ", ".join(missed) if missed else "HELD"))
        held += [] if missed else [way]
    return out + [f"take `{held[0]}`" if held else "NEITHER"]


def test(first):
    every = lines()
    assert len(every) == 80 == len({words for _, words, _ in every}) and sum(kind != "asked" for kind, _, _ in every) == 60
    way = ways(first)
    said = {name: next(tool["function"] for tool in ask["tools"] if tool["function"]["name"] == "act") for name, ask in way.items()}
    assert [said[name]["description"] for name in way] == [TODAY["act"], MARK, MARK] and [said[name]["parameters"]["properties"]["say"]["description"] for name in way] == [W.SAY["description"]] * 2 + [SAY]
    assert way["build"]["messages"] == way["both"]["messages"] and "say" not in json.dumps(next(tool for tool in first["tools"] if tool["function"]["name"] == "act"))
    once_more = lambda moves, answered=45: again({"build": collections.Counter(answered=45, moves=42), "mark": collections.Counter(answered=answered, moves=moves)})[-1]
    assert once_more(43).startswith("HELD") and once_more(42).startswith("MISSED") and once_more(44, 44).startswith("no verdict")
    good = dict(answered=80, silent=1, called=3, new=1, moves=41, asked=18)
    ends = lambda build=12, **mark: verdict({"build": collections.Counter(answered=60, called=build), "mark": collections.Counter({**good, **mark}), "both": collections.Counter(good)})[-1]
    assert ends() == "take `mark`" and ends(called=4) == ends(new=2) == ends(silent=2) == ends(moves=40) == ends(asked=17) == "take `both`" and ends(build=5).startswith("no verdict") and ends(answered=73).startswith("no verdict")


def main():
    first = T.every.kept()["first"]
    test(first)
    way_of, acts = ways(first), S.acts_of(first)
    todo = [(way, *one) for one in lines() for way in way_of if way != "build" or one[0] != "asked"]
    second = sys.argv[1:2] == ["again"]
    if second:
        todo = [one for one in todo if one[0] in FIRST and one[1] in ("tired", "sad", "glad")]
        assert len(todo) == 90
    if sys.argv[-1] == "dry":
        return print(len(todo), "calls;", MARK, "|", SAY)
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    for way, kind, words, new in todo:
        ask = way_of[way]
        talk = lane.ask(T.every.with_line(ask, words), ask["tools"])
        if talk is None:
            continue
        said, called, moved = W.told(talk[0] or "", talk[1], acts)
        some, about = count[way], kind != "asked"
        some["answered"] += 1
        some["silent"] += not said
        some["called"] += called and about
        some["new"] += called and about and new
        some["moves"] += moved and kind in ("tired", "sad", "glad")
        some["asked"] += moved and not about
        print(json.dumps({"way": way, "kind": kind, "new": new, "words": words, "says": said[:240], "text": (talk[0] or "")[:240], "calls": talk[1]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join((again if second else verdict)(count)), dict(lane.used))


if __name__ == "__main__":
    main()
