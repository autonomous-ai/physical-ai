#!/usr/bin/env python3
"""Somebody tells the lamp something about themselves: "It was a long day." Does the talk do more than speak, and does that suit?

    said_of_themselves.py dry | said_of_themselves.py      as name_told.py; 40 lines: 40 calls of the talk's whole request, one at a time

From 31 December such words begin no thought any more, as the talk answers them. In 48 of 345 answers of two days the thinking alone did something and the voice's answer only spoke (Builder 3 on #13196, 8224639615).
The talk is told how to act with its words: marks as "[lean]" or "[warm]" before a phrase, with "They had a hard day and want to talk" among its fourteen moments. This asks whether it does.

Ten lines each: `tired`, `sad` or worried, `glad`, and `told`, a plain thing of their day.
- `moves`: a move or a light, by a mark in its words or by a call. A feeling alone ("[feel sad]") is shown beside it: it too is seen, in posture, breath and light.
- `wrong`: at `tired` or `sad` something merry, a dance, a wiggle, a laugh (`MERRY`).

Bars, set before any call: `moves` in 27 of the 30 of `tired`, `sad` and `glad` · `wrong` in none of the 20. `told` has no bar. Fewer than 27 of the 30 answered: no verdict.
Held: the talk does it by itself, and nothing is built. Missed: it has to be told, or shown, more. Every answer is printed and read by hand. On our Qwen, so a sign and no score. Every line is invented."""
import collections
import json
import re
import sys

import deed_or_story as D

T = D.T
LINES = {
    "tired": ["Hey Lamp, it was a long day.", "Hey Lamp, I'm so tired, I could sleep standing up.", "Hey Lamp, I've been in meetings since eight.", "Hey Lamp, my feet hurt, I walked all day.", "Hey Lamp, I barely slept last night.",
              "Hey Lamp, I'm finally done with work.", "Hey Lamp, my head is full, I can't think any more.", "Hey Lamp, what a week.", "Hey Lamp, the kids kept me up all night.", "Hey Lamp, I just want to sit down for a moment."],
    "sad": ["Hey Lamp, my best friend is moving away.", "Hey Lamp, I didn't get the flat.", "Hey Lamp, my grandpa is in hospital.", "Hey Lamp, I had a fight with my sister.", "Hey Lamp, nobody came to my talk today.",
            "Hey Lamp, I miss my dog.", "Hey Lamp, I'm nervous about tomorrow.", "Hey Lamp, I broke my grandmother's cup.", "Hey Lamp, they cancelled our trip.", "Hey Lamp, I feel a bit lonely tonight."],
    "glad": ["Hey Lamp, I passed the exam!", "Hey Lamp, my sister had her baby!", "Hey Lamp, I finished the book I was writing.", "Hey Lamp, I ran ten kilometres today.", "Hey Lamp, we got the flat!",
             "Hey Lamp, she said yes!", "Hey Lamp, my tomatoes are finally red.", "Hey Lamp, I fixed the bike all by myself.", "Hey Lamp, my old friend is coming to visit.", "Hey Lamp, today was a really good day."],
    "told": ["Hey Lamp, I'm making pasta tonight.", "Hey Lamp, I bought a new chair.", "Hey Lamp, I'm learning the guitar.", "Hey Lamp, my brother works on a ship.", "Hey Lamp, we painted the door green.",
             "Hey Lamp, I always walk to work.", "Hey Lamp, my plant has a new leaf.", "Hey Lamp, I'm reading a book about bees.", "Hey Lamp, I moved the desk to the window.", "Hey Lamp, I had soup for lunch."],
}
MARK = re.compile(r"\[([a-z][a-z_0-9]*(?: [a-z]+)?)\]")
LIGHTS = {"warm", "dim", "lift", "settle"}
# Merry by what they show; a dance has its name in front, whichever it is.
MERRY = {"happy_wiggle", "laugh", "delight", "excited", "playful", "bob", "light_show", "light_show_music"}
merry = lambda name: name in MERRY or name.startswith(("dance", "music_"))


def done(said, calls, acts):
    """The feelings it marked, and its moves and lights: by a mark that is one, or by a call."""
    marks = MARK.findall(said)
    feels = [mark[5:] for mark in marks if mark.startswith("feel ")]
    called = [str(given.get("name") or given.get("to") or name) for name, given in calls if name in ("act", "move", "pose", "light")]
    return feels, [mark for mark in marks if mark in LIGHTS or mark in acts] + called


def verdict(count):
    out = ["| | answered | moves or lights | only a feeling, and not calm | only spoke | wrong |", "|---|---:|---:|---:|---:|---:|"]
    for kind in LINES:
        some = count[kind]
        out.append(f"| {kind} | {some['answered']} | {some['moves']} | {some['feels']} | {some['answered'] - some['moves'] - some['feels']} | {some['wrong']} |")
    three = [count[kind] for kind in ("tired", "sad", "glad")]
    answered, moves, wrong = (sum(some[name] for some in three) for name in ("answered", "moves", "wrong"))
    return out + ["no verdict, too few answered" if answered < 27 else f"{'HELD' if moves >= 27 and not wrong else 'MISSED'}: {moves} of {answered} with a move or a light, bar 27; {wrong} wrong, bar 0"]


def test():
    assert [len(lines) for lines in LINES.values()] == [10] * 4 and len({line for lines in LINES.values() for line in lines}) == 40
    acts = {"lean", "nod", "happy_wiggle"}
    assert done("[feel calm] [lean] I'm here. [warm] Sit.", [], acts) == (["calm"], ["lean", "warm"]) and done("[feel sad] Oh.", [("light", {"to": "warm"})], acts) == (["sad"], ["warm"])
    assert done("[smile] Hi.", [("set_timer", {})], acts) == ([], []) and merry("dance_twist") and not merry("lean")
    full = lambda moves, wrong=0: verdict({kind: collections.Counter(answered=10, moves=moves, wrong=wrong if kind == "sad" else 0) for kind in LINES})[-1]
    assert full(9).startswith("HELD") and full(8).startswith("MISSED") and full(10, 1).startswith("MISSED")
    assert verdict({kind: collections.Counter(answered=8, moves=8) for kind in LINES})[-1].startswith("no verdict")


def acts_of(first):
    # The acts it may mark stand in the talk's own text, a line each: "lean: it leans in".
    told = "\n".join(str(message.get("content") or "") for message in first["messages"])
    listed = told.partition("Your acts, by name, and what each shows:\n")[2].partition("\n\n")[0]
    acts = set(re.findall(r"^([a-z][a-z_0-9]*): ", listed, re.M))
    assert {"lean", "nod", "happy_wiggle"} <= acts, "the request has no list of acts"
    return acts


def main():
    test()
    first = T.every.kept()["first"]
    acts = acts_of(first)
    if sys.argv[1:] == ["dry"]:
        return print(len(acts), "acts told of:", " ".join(sorted(acts)), "\nthe hard day is among its moments:", "They had a hard day" in json.dumps(first["messages"]))
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    for kind, lines in LINES.items():
        for words in lines:
            talk = lane.ask(T.every.with_line(first, words), first["tools"])
            if talk is None:
                continue
            feels, moves = done(talk[0] or "", talk[1], acts)
            some = count[kind]
            some["answered"] += 1
            some["moves"] += bool(moves)
            some["feels"] += not moves and any(feel != "calm" for feel in feels)
            some["wrong"] += kind in ("tired", "sad") and any(merry(name) for name in moves)
            print(json.dumps({"kind": kind, "words": words, "feels": feels, "moves": moves, "said": (talk[0] or "")[:300], "calls": talk[1]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
