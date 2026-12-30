#!/usr/bin/env python3
"""#13289 gives the light's function words of its own (`say`), as a move's had: whoever asks for a light hears them a round sooner. Does it also call the light where nobody asked?

    said_with_the_light.py dry | said_with_the_light.py      as its_own_moves_are_marks.py; 72 lines, two ways: 144 calls of the talk's whole request, one at a time

A move's `say` did that: print 4546, 12 of 40 who told the lamp about themselves got a call with a few words where it had marked, and two blind readers had rather the answer from before in 7 of 11 (#13270, 8227311374).
A light is the likelier one still: "[warm]" and "[dim]" are marks, and `light` is a function.
- `today`: no function of a move or a light has words, as in the second build (`e899101309`)
- `light`: `light` needs a `say`, with the words #13289 gives it (`506c219069`)
Lines: the 60 who tell of themselves, and twelve who ask for a light.

Bars, set before any call, all on `light`:
- `unasked`: of the 60, the light by its function at most 2, and at most 1 more than `today`
- `silent`: of the 60 an answer without a word at most 1 more than `today`; of the twelve at most 1, that's what it is for
- `asked`: of the twelve the light is called for 11
Fewer than 68 of 72 answered in either way: no verdict. Fewer than 4 of the twelve without a word in `today`: the gain doesn't show here, and it's said.
On our Qwen, so a sign and no score. Every line is invented."""
import collections
import copy
import json
import sys

import its_own_moves_are_marks as I
import said_of_themselves as S
import said_with_the_move as W

T = S.T
ASKED = ["Hey Lamp, make your light warm.", "Hey Lamp, a bit brighter, please.", "Hey Lamp, turn your light off.", "Hey Lamp, light on, please.", "Hey Lamp, make it blue.", "Hey Lamp, that's too bright.",
         "Hey Lamp, dim the light.", "Hey Lamp, can you make it cosier?", "Hey Lamp, white light, please.", "Hey Lamp, as bright as you can.", "Hey Lamp, be a candle for a minute.", "Hey Lamp, green, please."]


def with_words(first):
    first = copy.deepcopy(first)
    light = next(tool["function"] for tool in first["tools"] if tool["function"]["name"] == "light")
    light["parameters"]["properties"]["say"] = dict(W.SAY)
    light["parameters"]["required"] = [*light["parameters"].get("required", []), "say"]
    return first


def lines():
    return [(kind, words) for some in (S.LINES, I.NEW) for kind, all_ in some.items() for words in all_] + [("asked", words) for words in ASKED]


def told(said, calls):
    """Its words with the marks out, those in any call's `say` too, and whether the light was called."""
    words = " ".join([said] + [str(given.get("say") or "") for _, given in calls])
    return S.MARK.sub("", words).strip(), any(name == "light" for name, _ in calls)


def verdict(count):
    out = ["| | answered | of the 60: the light by its function | without a word | of the 12: the light is called | without a word |", "|---|---:|---:|---:|---:|---:|"]
    for way in ("today", "light"):
        some = count[way]
        out.append(f"| {way} | {some['answered']} | {some['unasked']} | {some['silent']} | {some['asked']} | {some['asked silent']} |")
    today, light = count["today"], count["light"]
    if min(today["answered"], light["answered"]) < 68:
        return out + ["no verdict, too few answered"]
    if today["asked silent"] < 4:
        out.append("the gain doesn't show here: few asks for a light are without a word today")
    missed = [name for name, holds in (("unasked", light["unasked"] <= min(2, today["unasked"] + 1)), ("silent", light["silent"] <= today["silent"] + 1 and light["asked silent"] <= 1), ("asked", light["asked"] >= 11)) if not holds]
    return out + ["MISSED: " + ", ".join(missed) if missed else "HELD"]


def test(first):
    every = lines()
    assert len(every) == 72 == len({words for _, words in every}) and sum(kind == "asked" for kind, _ in every) == 12
    light = lambda ask: next(tool["function"]["parameters"] for tool in ask["tools"] if tool["function"]["name"] == "light")
    assert "say" not in light(first)["properties"] and light(with_words(first))["required"] == ["to", "say"]
    assert told("[feel sad] [warm] I'm here.", []) == ("I'm here.", False) and told("", [("light", {"to": "warm", "say": "Oh no."})]) == ("Oh no.", True) and told("", [("light", {"to": "warm"})]) == ("", True)
    good = {"answered": 72, "unasked": 2, "silent": 2, "asked": 11, "asked silent": 1}
    ends = lambda now=None, **other: verdict({"today": collections.Counter({"answered": 72, "unasked": 1, "silent": 1, "asked": 12, "asked silent": 9, **(now or {})}), "light": collections.Counter({**good, **other})})[-1]
    assert ends() == "HELD" and ends(unasked=3) == ends(now={"unasked": 0}) == "MISSED: unasked" and ends(silent=3) == ends(**{"asked silent": 2}) == "MISSED: silent" and ends(asked=10) == "MISSED: asked" and ends(answered=67).startswith("no verdict")


def main():
    first = T.every.kept()["first"]
    test(first)
    way_of = {"today": first, "light": with_words(first)}
    if sys.argv[1:] == ["dry"]:
        return print(2 * len(lines()), "calls")
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    for kind, words in lines():
        for way, ask in way_of.items():
            talk = lane.ask(T.every.with_line(ask, words), ask["tools"])
            if talk is None:
                continue
            says, lit = told(talk[0] or "", talk[1])
            some, asked = count[way], kind == "asked"
            some["answered"] += 1
            some["asked" if asked else "unasked"] += lit
            some["asked silent" if asked else "silent"] += not says
            print(json.dumps({"way": way, "kind": kind, "words": words, "says": says[:240], "text": (talk[0] or "")[:240], "calls": talk[1]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
