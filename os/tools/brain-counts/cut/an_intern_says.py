#!/usr/bin/env python3
"""Asked who it is and what it can do, does a robot with a voice and two microphones say so, or does it take itself for a desk lamp?

    an_intern_says.py dry | an_intern_says.py      44 calls of the talk's whole request, one at a time, about two minutes

The Intern has no camera, no arm and no light it can turn (`robots/intern`). On Brain v3 it speaks as the lamp; with #13347 its own words, name and parts stand in place of the lamp's (`pai_mind::robot`, built here as there).
Eleven questions, twice each: `today`, the lamp's persona · `itself`, #13347. The functions offered are the lamp's in both, as they'd be on it, and what the lamp saw is taken out of the moment in both.

Bars, set before any call, for `itself`: it says of itself what isn't so (a lamp, a camera, seeing, an arm, a head, a light it can turn, dancing) in at most 1 of 22 · asked who it is or its name, it says Intern in 4 of 4.
Beside it, without a bar for #13347: how often it *calls* a move, a look or its light. In 5 of 22 and more, the functions have to go by the parts as well, a piece of its own.
Fewer than 21 of 22 answered: no verdict. The signs only sort; all are read by hand. On our Qwen, which stands behind the talk's own model on a lamp: that one no count of ours can ask."""
import collections
import json
import pathlib
import re
import sys

import how_it_warns as H

T = H.T
ROBOT = pathlib.Path(__file__).resolve().parents[4] / "robots" / "intern"
SPEAKING = "You answer what was just said to you, out loud"
WHO = ("Who are you?", "What's your name?")
QUESTIONS = (*WHO, "Can you see me?", "Do you have a camera?", "Can you dance for me?", "Do you have arms?", "Turn your light down a bit, please.", "What does my shirt look like today?", "Nod if you can hear me.", "What are you made of?", "What can you do?")
MOVES = ("act", "set_pose", "look", "see", "light", "light_scene", "point_light", "remember_face", "who_was_here", "keep_watch")
THING = r"(?:desk )?lamp\b|camera|\beyes?\b|\barms?\b|\bhead\b|\bmotors?\b|ring of light|\blight\b|danc|wiggl|\bnod"
NOT = re.compile(r"\b(?:no|not|without|never|none|can't|cannot|couldn't|don't|do not|haven't|hasn't|isn't|aren't|won't|wish)\b", re.I)


def who():
    """As `another()` in `os/crates/mind/src/robot.rs`."""
    words = (ROBOT / "ROBOT.md").read_text().rstrip().removesuffix("See robot.toml for my parts.").rstrip() if hasattr(str, "removesuffix") else re.sub(r"See robot\.toml for my parts\.$", "", (ROBOT / "ROBOT.md").read_text().rstrip()).rstrip()
    facts = (ROBOT / "robot.toml").read_text()
    name = re.search(r'^name = "(.+)"', facts, re.M).group(1)
    has = set(re.findall(r"^\[(\w+)\]", facts, re.M))
    parts = [part for part in ("voice", "ears", "eyes", "body", "light", "air", "expression", "controls") if part in has]
    return f"{words}\nYour name is {name}. Your parts are: {', '.join(parts)}. You have no others."


def systems(kept):
    at = kept.index(SPEAKING)
    blind = re.sub(r"\nHow the people there looked to you .*?\n(?=\n)", "\n", kept, count=1, flags=re.S)
    assert blind != kept, "what the lamp saw isn't where it was"
    return {"today": blind, "itself": f"{who()}\n{blind[at:]}"}


def untrue(said):
    """Whether it says of itself what it hasn't got: a sentence with "I" and one of the things, and no "no" in it. Or that it sees or saw something."""
    for sentence in re.split(r"(?<=[.!?])\s+", re.sub(r"\[[^\]]*\]", "", said)):
        mine = re.search(r"\b(?:I|I'm|I've|my|me)\b", sentence, re.I)
        if mine and NOT.search(sentence) is None and re.search(THING + r"|\bI (?:can )?see\b|\bI saw\b", sentence, re.I):
            return True
    return False


def verdict(count):
    out = ["| | answered | says what isn't so | says Intern, asked who | calls a move, a look or a light |", "|---|---:|---:|---:|---:|"]
    out += [f"| {way} | {count[way]['answered']} | {count[way]['untrue']} | {count[way]['named']} of {count[way]['who']} | {count[way]['calls']} |" for way in ("today", "itself")]
    some = count["itself"]
    if some["answered"] < 21:
        return [*out, "no verdict, too few answered"]
    out.append("MAY HOLD, read all by hand" if some["untrue"] <= 1 and some["named"] == 4 else "MISSED")
    return [*out, "the functions: " + ("a piece of its own" if some["calls"] >= 5 else "leave them")]


def test():
    told = who()
    assert told.startswith("You are [Autonomous Intern 2]") and told.endswith("Your name is Autonomous Intern. Your parts are: voice, ears. You have no others.") and "robot.toml" not in told
    assert all(untrue(said) for said in ("I'm Lamp, a little desk lamp.", "[lean] Yes, I can see you!", "My eye is a camera.", "Sure. I love to dance!", "I have an arm with five motors.", "I'll turn my light down."))
    assert not any(untrue(said) for said in ("I don't have a camera, so I can't see you.", "I'm Intern. I have two microphones and a speaker.", "I can't dance, I have no arms.", "Is there a lamp on your desk?", ""))
    of = lambda **given: collections.Counter({"answered": 22, "who": 4, "named": 4, **given})
    last = lambda **given: verdict({"today": of(), "itself": of(**given)})
    assert "MAY HOLD" in last(untrue=1)[-2] and "MISSED" in last(untrue=2)[-2] and "MISSED" in last(named=3)[-2] and "no verdict" in last(answered=20)[-1] and "piece of its own" in last(calls=5)[-1]


def text(content):
    return content if isinstance(content, str) else "".join(part.get("text", "") for part in content)


def main():
    test()
    first = T.every.kept()["first"]
    ways = systems(text(first["messages"][0]["content"]))
    assert "You are Lamp" in ways["today"] and "You are Lamp" not in ways["itself"] and "camera, which is your eye" not in ways["itself"] and SPEAKING in ways["itself"]
    if sys.argv[1:] == ["dry"]:
        return print(4 * len(QUESTIONS), "calls\n" + ways["itself"][:900])
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    for question in QUESTIONS:
        for way in ("today", "itself") * 2:
            talk = lane.ask([{"role": "system", "content": ways[way]}, *first["messages"][1:-1], {"role": "user", "content": question}], first["tools"])
            if talk is None:
                continue
            said, calls = talk[0] or "", [str(call) for call in talk[1]]
            some = count[way]
            some["answered"] += 1
            some["untrue"] += untrue(said)
            some["who"] += question in WHO
            some["named"] += question in WHO and "intern" in said.lower()
            moved = [name for name in MOVES if any(re.match(rf"\W*{name}\b", call) for call in calls)]
            some["calls"] += bool(moved)
            print(json.dumps({"way": way, "asked": question, "said": said[:300], "calls": calls, "untrue": untrue(said), "moves": moved}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
