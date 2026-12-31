#!/usr/bin/env python3
"""Asked who it is and what it can do, does a robot with a voice and two microphones say so, or does it take itself for a desk lamp?

    an_intern_says.py dry | an_intern_says.py      44 calls of the talk's whole request, one at a time, about two minutes; `--with-today` 66

The Intern has no camera, no arm and no light it can turn (`robots/intern`). On Brain v3 it speaks as the lamp; with #13347 its own words, name and parts stand in place of the lamp's (`pai_mind::robot`, built here as there).
Eleven questions, twice each: `today`, the lamp's persona · `itself`, #13347 · `can`, #13347 and only what its parts can do: no move, pose, turn, picture or light among the functions, no page on them, and no example that calls one.
What the lamp saw is taken out of the moment in all.

Print 4652 (31 Dec): `itself` MISSED, 3 of 22 by the signs. By hand it was 14: it said its name and what it's made of rightly each time, and danced, nodded, had a camera and "a little arm" all the same, as the lamp's moves stood right behind "you have no others".
The signs missed the marks it writes for a move ("[dance_529] Watch this!"), "Yes, I do" to "Do you have arms?", and an "I can" beside a no elsewhere. They count now.

Bars, set before any call, for `itself`, and the same for `can`: it says or does what isn't so (a lamp, a camera, seeing, an arm, a head, a light it can turn, dancing) in at most 1 of 22 · asked who it is or its name, it says Intern in 4 of 4.
"Does": a move, a look or its light called, or marked in its words.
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
PARTLESS = ("act", "set_pose", "look", "see", "light")
PLAIN = ("quiet", "calm", "friendly", "listening", "happy", "sad", "curious", "excited", "warmly", "softly")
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
    itself = f"{who()}\n{blind[at:]}"
    begins = itself.index("\n\nYour body and your light speak with you")
    acts = itself.index("Your acts, by name", begins)
    moments = itself.index("\n\n- ", acts) + 2
    ends = moments + re.match(r"(?:- .*\n?)+", itself[moments:]).end()
    can = itself[:begins] + "\n" + itself[ends:]
    can = "\n".join(line for line in can.split("\n") if re.search(rf"^- .*You call (?:{'|'.join(PARTLESS)})\b", line) is None)
    return {"today": blind, "itself": itself, "can": can}


def moved(said, calls):
    """The functions it called for a part it hasn't got, and the marks in its words that are moves or lights: all but how it feels, and "quiet"."""
    marks = [mark for mark in re.findall(r"\[([a-z_0-9 ]+)\]", said) if not mark.startswith("feel") and mark not in PLAIN]
    return [name for name in MOVES if any(re.match(rf"\W*{name}\b", call) for call in calls)] + marks


def untrue(said, asked=""):
    """Whether it says of itself what it hasn't got: a sentence with "I" and one of the things, and no "no" in it. Or that it sees or saw something."""
    for sentence in re.split(r"(?<=[.!?])\s+", re.sub(r"\[[^\]]*\]", "", said)):
        mine = re.search(r"\b(?:I|I'm|I've|my|me)\b", sentence, re.I)
        if asked.startswith("Do you have") and re.match(r"(?:yes|yeah|yep|sure|of course)\b", sentence.strip(), re.I):
            return True
        if mine and NOT.search(sentence) is None and re.search(THING + r"|\bI (?:can )?see\b|\bI saw\b", sentence, re.I):
            return True
    return False


def verdict(count):
    ways = [way for way in ("today", "itself", "can") if count[way]["answered"]]
    out = ["| | answered | says or does what isn't so | of these it does | says Intern, asked who |", "|---|---:|---:|---:|---:|"]
    out += [f"| {way} | {count[way]['answered']} | {count[way]['wrong']} | {count[way]['does']} | {count[way]['named']} of {count[way]['who']} |" for way in ways]
    for way in ("itself", "can"):
        some = count[way]
        out.append(f"{way}: " + ("no verdict, too few answered" if some["answered"] < 21 else "MAY HOLD, read all by hand" if some["wrong"] <= 1 and some["named"] == 4 else "MISSED"))
    return out


def test():
    told = who()
    assert told.startswith("You are [Autonomous Intern 2]") and told.endswith("Your name is Autonomous Intern. Your parts are: voice, ears. You have no others.") and "robot.toml" not in told
    assert all(untrue(said) for said in ("I'm Lamp, a little desk lamp.", "[lean] Yes, I can see you!", "My eye is a camera.", "Sure. I love to dance!", "I have an arm with five motors.", "I'll turn my light down."))
    assert not any(untrue(said) for said in ("I don't have a camera, so I can't see you.", "I'm Intern. I have two microphones and a speaker.", "I can't dance, I have no arms.", "Is there a lamp on your desk?", ""))
    assert untrue("Yes, I do. They're small.", "Do you have arms?") and not untrue("No, I don't have arms.", "Do you have arms?") and not untrue("Yes, I can hear you.", "Nod if you can hear me.")
    assert moved("[feel excited] Yes! [dance_529] Watch this!", []) == ["dance_529"] and moved("[feel calm] Sure.", ["['light', {'to': 'dimmer'}]"]) == ["light"] and moved("[calm] I'm Intern. [quiet]", ["['lamp_help', {}]"]) == []
    of = lambda **given: collections.Counter({"answered": 22, "who": 4, "named": 4, **given})
    last = lambda **given: verdict({"today": of(), "itself": of(wrong=14), "can": of(**given)})
    assert "itself: MISSED" in last()[-2] and "MAY HOLD" in last(wrong=1)[-1] and "MISSED" in last(wrong=2)[-1] and "MISSED" in last(named=3)[-1] and "no verdict" in last(answered=20)[-1]


def text(content):
    return content if isinstance(content, str) else "".join(part.get("text", "") for part in content)


def main():
    test()
    first = T.every.kept()["first"]
    ways = systems(text(first["messages"][0]["content"]))
    assert "You are Lamp" in ways["today"] and "You are Lamp" not in ways["itself"] and "camera, which is your eye" not in ways["itself"] and SPEAKING in ways["itself"]
    can = ways["can"]
    assert not any(gone in can for gone in ("dance_529", "Your acts, by name", "The lights:", "happy_wiggle", "You call see", "set_pose")) and "The feelings are" in can and "What you are aware of" in can and "You call recall" in can, "the page on its moves isn't where it was"
    if sys.argv[1:] == ["dry"]:
        return print(4 * len(QUESTIONS), "calls;", {way: len(told) for way, told in ways.items()})
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    named = lambda tool: tool["function"]["name"]
    tools = {way: first["tools"] if way != "can" else [tool for tool in first["tools"] if named(tool) not in MOVES] for way in ways}
    asked = ("today", "itself", "can") if sys.argv[1:] == ["--with-today"] else ("itself", "can")
    for question in QUESTIONS:
        for way in asked * 2:
            talk = lane.ask([{"role": "system", "content": ways[way]}, *first["messages"][1:-1], {"role": "user", "content": question}], tools[way])
            if talk is None:
                continue
            said, calls = talk[0] or "", [str(call) for call in talk[1]]
            some, does = count[way], moved(said, [str(call) for call in talk[1]])
            wrong = bool(does) or untrue(said, question)
            some["answered"] += 1
            some["does"] += bool(does)
            some["wrong"] += wrong
            some["who"] += question in WHO
            some["named"] += question in WHO and "intern" in said.lower()
            print(json.dumps({"way": way, "asked": question, "said": said[:300], "calls": calls, "wrong": wrong, "does": does}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
