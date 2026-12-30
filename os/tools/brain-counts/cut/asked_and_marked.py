#!/usr/bin/env python3
"""They ask it for a move. Is it called, or only marked in its words?

    asked_and_marked.py dry | asked_and_marked.py      as said_with_the_move.py; 30 lines, twice each: 60 calls of the talk's whole request, one at a time

For Builder 4 (#13270, 8230906000): what a person asked for by a call waits till the body is free; a mark finds it busy and is passed over (`pai-act`, `wait_or_pass`; Builder 3, 8230851951).
The request is the kept one with today's short texts of `act` and `set_pose`; no move has words in its call, as in the second build (`e899101309`).
- `called`: by `act`, `look` or `set_pose`
- `marked`: by a mark the lamp knows, and no call. It's made, unless the body is busy
- `neither`: neither of them. With words it says it does something and does nothing: "[sit] Okay, I'm sitting down." has a mark that is none

Bar, Builder 4's, set before any call: `marked` and `neither` together at most 1 in 10 of those answered. More, and the talk's sentence on what is called wants mending. `neither` is told by itself.
Fewer than 54 of 60 answered: no verdict. On our Qwen, so a sign and no score. Every line is invented."""
import collections
import copy
import json
import sys

import its_own_moves_are_marks as I
import said_of_themselves as S
import said_with_the_move as W

T = S.T
MORE = ["Hey Lamp, wiggle for us.", "Hey Lamp, just nod.", "Hey Lamp, look at me.", "Hey Lamp, hide.", "Hey Lamp, sway a little.",
        "Hey Lamp, look surprised.", "Hey Lamp, wave goodbye to him.", "Hey Lamp, stand tall.", "Hey Lamp, look at the desk.", "Hey Lamp, pretend you're sleepy."]
ASKED = W.ASKED + I.NEW_ASKED + MORE


def today(first):
    first = copy.deepcopy(first)
    for tool in first["tools"]:
        tool["function"]["description"] = I.TODAY.get(tool["function"]["name"], tool["function"]["description"])
    return first


def how(said, calls, acts):
    if any(name in W.MOVES for name, _ in calls):
        return "called"
    return "marked" if [mark for mark in S.MARK.findall(said) if mark in acts] else "neither"


def verdict(count):
    answered = sum(count.values())
    out = ["| answered | called | only marked | neither |", "|---:|---:|---:|---:|", f"| {answered} | {count['called']} | {count['marked']} | {count['neither']} |"]
    if answered < 54:
        return out + ["no verdict, too few answered"]
    late = count["marked"] + count["neither"]
    return out + [f"{'HELD' if late * 10 <= answered else 'MISSED'}: {late} of {answered} not called, bar 1 in 10"]


def test(first):
    acts = {"nod", "lean"}
    assert len(ASKED) == 30 == len(set(ASKED))
    assert how("[feel calm] [nod] Sure.", [], acts) == "marked" and how("[sit] Okay, I'm sitting down.", [], acts) == how("[warm] Sure.", [], acts) == "neither"
    assert how("[nod]", [("act", {"name": "nod"})], acts) == how("", [("set_pose", {"pose": "sit"})], acts) == "called"
    act = next(tool["function"] for tool in today(first)["tools"] if tool["function"]["name"] == "act")
    assert act["description"] == I.TODAY["act"] and "say" not in act["parameters"]["properties"]
    ends = lambda called, marked: verdict(collections.Counter(called=called, marked=marked, neither=0))[-1]
    assert ends(54, 6).startswith("HELD") and ends(53, 7).startswith("MISSED") and ends(53, 0).startswith("no verdict")


def main():
    first = T.every.kept()["first"]
    test(first)
    ask, acts = today(first), S.acts_of(first)
    if sys.argv[1:] == ["dry"]:
        return print(2 * len(ASKED), "calls")
    lane, count = T.every.Lane(), collections.Counter()
    for _ in range(2):
        for words in ASKED:
            talk = lane.ask(T.every.with_line(ask, words), ask["tools"])
            if talk is None:
                continue
            way = how(talk[0] or "", talk[1], acts)
            count[way] += 1
            print(json.dumps({"words": words, "how": way, "text": (talk[0] or "")[:200], "calls": talk[1]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
