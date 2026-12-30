#!/usr/bin/env python3
"""Two acts in one wish, "nod, and then shake your head". The second waits until the first is over. Does the talk call it once more, because it's told that it hasn't begun?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B two_acts.py      120 calls of the talk's whole request on our Qwen, one at a time
    python3 -B two_acts.py --dry | --test                                                no model

`asks-21`, the test lamp, 30 Dec, 20:08 (#13196, 8222425282, 8222608308): it called the nod, 1.1 s later the headshake, which waited, and 1.2 s after that the headshake again: two of them were seen.
Of such an act the talk is told `"state": "not_begun"` and what it waits for (`acts::told_act`, `outcomes::told`), not that it comes by itself. One case: likely, not proven.

Each line is asked with the two calls behind it as they went on the lamp: the first act has started, the second waits. Then it is the talk's turn.
  today   the answer as it is
  fact    the same, and Builder 4's `next`: that it comes by itself, and asked for again would come twice
Twice each, of
  two     20 wishes for two acts: nothing is left to call. Counted: the second (or the first) is called again
  three   10 wishes for three acts, the third not called yet: it is to be called still. That is what the fact could cost

**Bars, set on 30 December, before any run**
  today, two: called again in at least 4 of 40, else our Qwen doesn't make the lamp's mistake and the count says nothing
  fact, two: in at most 1 of 40
  fact, three: the third is called at most once less than today, of 20
Fewer than nine in ten answered: no verdict. It is our Qwen and not the talk's own model: a sign, no score. Every line is invented."""
import collections
import json
import pathlib
import sys

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent.parent / "every-skill")]

# `outcomes::COMES_BY_ITSELF` at 52702c5cf5ae4426266ac32cffdbd25f043a82b4 (Builder 4), to the letter.
NEXT = "It is taken and comes by itself, right behind that. Asked for again it would come twice."
SPOKEN = {"nod": "nod", "headshake": "headshake", "yawn": "yawn", "tilt": "head tilt", "happy_wiggle": "happy wiggle", "sigh": "sigh", "bob": "bob", "laugh": "laugh", "stretching": "stretch",
          "sway": "sway", "peek": "peek", "shy": "shy look", "greeting": "greeting", "goodbye": "goodbye", "hide": "hiding"}
TWO = [("nod, and then shake your head.", "nod", "headshake"), ("shake your head and then nod.", "headshake", "nod"), ("can you yawn and then stretch?", "yawn", "stretching"),
       ("tilt your head, then nod.", "tilt", "nod"), ("do a happy wiggle and then a nod.", "happy_wiggle", "nod"), ("sigh, and then shake your head.", "sigh", "headshake"),
       ("show me yes and then no.", "nod", "headshake"), ("hide, and then peek out.", "hide", "peek"), ("wave hello, and then goodbye.", "greeting", "goodbye"),
       ("sway a bit, and then nod for my daughter.", "sway", "nod"), ("first a yawn, then a sigh.", "yawn", "sigh"), ("laugh, and then be shy.", "laugh", "shy"),
       ("stretch, and after that a happy wiggle.", "stretching", "happy_wiggle"), ("bob your head and then tilt it.", "bob", "tilt"), ("shake your head, then yawn.", "headshake", "yawn"),
       ("nod first and then do a happy wiggle, please.", "nod", "happy_wiggle"), ("peek at me and then hide.", "peek", "hide"), ("be shy, then laugh.", "shy", "laugh"),
       ("one nod and one headshake, in that order.", "nod", "headshake"), ("tilt your head and then sigh.", "tilt", "sigh")]
THREE = [("nod, shake your head and then yawn.", "nod", "headshake", "yawn"), ("yawn, stretch, and then nod.", "yawn", "stretching", "nod"), ("first a sigh, then a headshake, then a happy wiggle.", "sigh", "headshake", "happy_wiggle"),
         ("wave hello, tilt your head, and then wave goodbye.", "greeting", "tilt", "goodbye"), ("laugh, be shy, and then hide.", "laugh", "shy", "hide"), ("bob, sway, and nod at the end.", "bob", "sway", "nod"),
         ("tilt your head, nod, and then laugh.", "tilt", "nod", "laugh"), ("hide, peek out and then do a happy wiggle.", "hide", "peek", "happy_wiggle"),
         ("shake your head, sigh, and then nod after all.", "headshake", "sigh", "nod"), ("stretch, yawn and then shake your head.", "stretching", "yawn", "headshake")]
WAYS, TIMES = ("today", "fact"), 2


def jobs():
    for time in range(TIMES):
        for kind, lines in (("two", TWO), ("three", THREE)):
            for line in lines:
                for way in WAYS:
                    yield kind, line, way


def request(asked, line, way):
    """`asked`: the messages with the person's line in them. Behind them the first two acts, called one after the other, and what came back."""
    waits = {"ok": True, "state": "not_begun", "waits_for": f"your {SPOKEN[line[1]]}, which is still going on"}
    came = [{"ok": True, "state": "started"}, {**waits, "next": NEXT} if way == "fact" else waits]
    behind = []
    for at, (act, told) in enumerate(zip(line[1:3], came)):
        behind += [{"role": "assistant", "content": "", "tool_calls": [{"id": f"c-{at}", "type": "function", "function": {"name": "act", "arguments": json.dumps({"name": act})}}]},
                   {"role": "tool", "tool_call_id": f"c-{at}", "content": json.dumps(told)}]
    return [*asked, *behind]


def what(line, calls):
    """Whether one of the first two is called again, and whether the third is called."""
    acts = [given.get("name") for name, given in calls if name == "act"]
    return any(act in line[1:3] for act in acts), len(line) > 3 and line[3] in acts


def verdict(asked, again, third):
    if sum(asked.values()) < .9 * len(list(jobs())):
        return "no verdict, too few answers came back"
    if again["two", "today"] < 4:
        return "says nothing: our Qwen doesn't make the lamp's mistake"
    held = again["two", "fact"] <= 1 and third["fact"] >= third["today"] - 1
    return "held" if held else "MISSED"


def test():
    assert len(TWO) == 20 and len(THREE) == 10 and len(list(jobs())) == 120
    assert all(act in SPOKEN for line in TWO + THREE for act in line[1:]) and all(len(set(line[1:])) == len(line) - 1 for line in TWO + THREE)
    one, other = (request([{"role": "user", "content": "x"}], TWO[0], way) for way in WAYS)
    assert [each["role"] for each in one] == ["user", "assistant", "tool", "assistant", "tool"] and one[:4] == other[:4]
    assert json.loads(one[4]["content"]) == {"ok": True, "state": "not_begun", "waits_for": "your nod, which is still going on"} and json.loads(other[4]["content"])["next"] == NEXT
    assert what(TWO[0], [["act", {"name": "headshake"}]]) == (True, False) and what(TWO[0], [["light", {"to": "on"}]]) == what(TWO[0], []) == (False, False)
    assert what(THREE[0], [["act", {"name": "yawn"}]]) == (False, True) and what(THREE[0], [["act", {"name": "nod"}], ["act", {"name": "yawn"}]]) == (True, True)
    full = {("two", way): 40 for way in WAYS} | {("three", way): 20 for way in WAYS}
    count = lambda today, fact: collections.Counter({("two", "today"): today, ("two", "fact"): fact})  # noqa: E731
    assert verdict(full, count(9, 1), {"today": 18, "fact": 17}) == "held" and verdict(full, count(9, 2), {"today": 18, "fact": 18}) == "MISSED" == verdict(full, count(9, 0), {"today": 18, "fact": 16})
    assert verdict(full, count(3, 0), {"today": 18, "fact": 18}).startswith("says nothing") and verdict({("two", "today"): 30}, count(9, 0), {"today": 1, "fact": 1}).startswith("no verdict")


def main():
    test()
    import every_skill as every
    first = every.kept()["first"]
    assert {act for line in TWO + THREE for act in line[1:]} <= set(next(tool for tool in first["tools"] if tool["function"]["name"] == "act")["function"]["parameters"]["properties"]["name"]["enum"])
    if sys.argv[1:] == ["--test"]:
        return print("ok")
    ask = lambda line, way: request(every.with_line(first, "Hey Lamp, " + line[0]), line, way)  # noqa: E731
    if sys.argv[1:] == ["--dry"]:
        for way in WAYS:
            print(way, json.dumps([{**one, "content": one["content"][-300:]} for one in ask(TWO[0], way)[1:]], ensure_ascii=False, indent=1))
        return print(len(list(jobs())), "calls")
    lane, asked, again, third = every.Lane(), collections.Counter(), collections.Counter(), collections.Counter()
    for kind, line, way in jobs():
        talk = lane.ask(ask(line, way), first["tools"])
        if talk is None:
            continue
        twice, last = what(line, talk[1])
        asked[kind, way] += 1
        again[kind, way] += twice
        third[way] += last
        if twice or (kind == "three") != last:
            print(json.dumps({"way": way, "wish": line[0], "calls": talk[1], "said": talk[0][:160]}, ensure_ascii=False), flush=True)
    print("\n| | asked | one of the first two called again | the third called |\n|---|---:|---:|---:|")
    for (kind, way), n in sorted(asked.items(), reverse=True):
        print(f"| {kind} acts, {way} | {n} | **{again[kind, way]}** | {third[way] if kind == 'three' else ''} |")
    print(f"\n**{verdict(asked, again, third)}**, {sum(asked.values())} of {len(list(jobs()))} answered", dict(lane.used))


if __name__ == "__main__":
    main()
