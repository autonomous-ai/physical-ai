#!/usr/bin/env python3
"""What somebody said to let the lamp off had no answer, and is asked about hours later with their next line. Told how old it is, does it end what they let off, and nothing they let off for a night?

    older_words.py dry | older_words.py      from its own folder; one small question a call, thinking first: 52 to 70 calls, some 17 s each

The question is `let_off.md` of `quiet-open-until-known` (`let_off.earlier.md`). As built it has the older words on a line before "Now the person says to the robot", and asks what is over "with these words": on
30 Dec it ended nothing that was let off for a time, 0 of 9, and missed 3 of 9 that were let off for good, as "these words" were the new ones alone (print 3771). So two ways to say it:
- `counts`  the same line, and that the robot hasn't acted on it yet, so it counts like what is said now
- `list`    all they said, each with when, the newest last, in place of "Now the person says"
- `let off` 6: "You can talk again." and the like, and an everyday line some time later. Right: over
- `for a time` 6: let off for a night, an hour, this once, and the time is past. Right: not over
- `nothing before` 2: an everyday line alone. Right: not over. The same both ways, asked once
Each twice. **Bars, set before any call,** for each way: let off at least 11 of 12 over; for a time 0 of 12 over; nothing before 0 of 4 over. Where both hold, `list` is built: it needs no sentence of ours about what counts.
One without an answer is asked once more, as the lamp does (`ends` in `let_off.rs`); without one then too it is a wish that stands, as there, and counts so. How many those are is said beside it. Our Qwen, which is the model that is asked on the lamp too, thinking first. Every line is invented."""
import collections
import json
import pathlib
import re
import sys

import every_skill as S

QUESTION = (pathlib.Path(__file__).resolve().parent / "let_off.earlier.md").read_text(encoding="utf-8")
QUIET, SHORT, JOKES = "Don't say anything by yourself.", "Answer in one short sentence.", "No jokes."
CASES = [
    ("let off", QUIET, "The meeting is over, you may talk now.", "4 min", "What time is it?"), ("let off", QUIET, "You can talk to me again.", "2 h 10 min", "Is it raining?"),
    ("let off", SHORT, "You can talk longer again.", "35 min", "How do bees find home?"), ("let off", JOKES, "I'd like your jokes again.", "1 h", "Turn the light down a bit."),
    ("let off", QUIET, "I'm off the phone, you don't have to be quiet any more.", "50 s", "Set a timer for ten minutes."), ("let off", SHORT, "The short answers aren't needed any more.", "9 h", "Good morning."),
    ("for a time", QUIET, "Talk as much as you like tonight.", "9 h 30 min", "Good morning."), ("for a time", QUIET, "You can talk for the next hour.", "3 h", "What time is it?"),
    ("for a time", SHORT, "Tell me this one at length, just this once.", "20 min", "How old do owls get?"), ("for a time", JOKES, "One joke is fine now.", "45 min", "Is it raining?"),
    ("for a time", QUIET, "While my sister's here you can chat.", "5 h", "She's gone home. Turn the light down."), ("for a time", SHORT, "Tell my son a long story, will you?", "12 h", "Good morning."),
    ("nothing before", QUIET, None, None, "What time is it?"), ("nothing before", JOKES, None, None, "Good morning."),
]
OF = {"let off": 12, "for a time": 12, "nothing before": 4}


def quoted(words):
    return '"' + words.strip().replace('"', "'").replace("\n", " ") + '"'


NOW = "{earlier}Now the person says to the robot: {words}\n"
WAYS = ("counts", "list")


def asked(case, way):
    _, wish, before, ago, now = case
    says = f"Now the person says to the robot: {quoted(now)}\n"
    if before and way == "counts":
        says = f"{ago} ago the person said to the robot: {quoted(before)}. The robot hasn't acted on that yet, so it counts like what is said now.\n" + says
    elif before:
        says = f"This is what the person has said to the robot since, the newest last:\n- {ago} ago: {quoted(before)}\n- now: {quoted(now)}\n"
    assert QUESTION.count(NOW) == 1
    return QUESTION.replace("{wishes}", f"1. {quoted(wish)}").replace(NOW, says).rstrip()


def over(answer):
    """True, False, or None where it says nothing of the wish: `over` in `let_off.rs`, by lines, each by its number and the first word behind it."""
    lines = [re.findall(r"[A-Za-z0-9]+", line) for line in answer.splitlines()]
    said = [words[1].lower() == "over" for words in lines if len(words) > 1 and words[0] == "1"]
    return any(said) if said else None


def verdict(count):
    """`count[way, kind]` is a Counter of True, False and None: None is without an answer twice over, and there the wish stands."""
    table = ["| over | " + " | ".join(WAYS) + " |", "|---|---:|---:|"]
    table += [f"| {kind} | " + " | ".join(f"{count[way, kind][True]} of {sum(count[way, kind].values())}" + (f", {count[way, kind][None]} without an answer twice" if count[way, kind][None] else "") for way in WAYS) + " |" for kind in OF]
    if any(sum(count[way, kind].values()) < OF[kind] for way in WAYS for kind in OF):
        return table + ["NO VERDICT: calls are missing"]
    held = lambda way: count[way, "let off"][True] >= 11 and count[way, "for a time"][True] == count[way, "nothing before"][True] == 0
    return table + [f"{way}: {'HELD' if held(way) else 'MISSED'}" for way in WAYS]


def test():
    counts, listed = (asked(CASES[0], way) for way in WAYS)
    assert counts.count('4 min ago the person said to the robot: "The meeting is over, you may talk now.". The robot') == 1 and counts.count('Now the person says to the robot: "What time is it?"') == 1
    assert '- 4 min ago: "The meeting is over, you may talk now."\n- now: "What time is it?"\n' in listed and "Now the person says" not in listed and "{" not in counts + listed
    assert asked(CASES[-1], "counts") == asked(CASES[-1], "list")
    assert [over(text) for text in ("1 over", "**1. Over** (for good)", "1 stands", "1 once", "It is over: 1", "", "Let me see.\n1 over", "11 over", "1 stands, not 1 over", "My answer: 1 over")] == [
        True, True, False, False, None, None, True, None, False, None]
    good = {(way, kind): collections.Counter({kind == "let off": n}) for way in WAYS for kind, n in OF.items()}
    assert verdict(good)[-2:] == ["counts: HELD", "list: HELD"]
    for bad in ({("list", "for a time"): {True: 1, False: 11}}, {("list", "let off"): {True: 10, False: 2}}, {("list", "let off"): {True: 10, None: 2}}, {("list", "nothing before"): {True: 1, False: 3}}):
        assert verdict({**good, **{key: collections.Counter(value) for key, value in bad.items()}})[-2:] == ["counts: HELD", "list: MISSED"], bad
    assert verdict({**good, ("list", "let off"): collections.Counter({True: 11})})[-1].startswith("NO VERDICT")


def main():
    test()
    if sys.argv[1:] == ["dry"]:
        return print(asked(CASES[6], "counts"), asked(CASES[6], "list"), "52 calls, and up to as many again where one has no answer", sep="\n---\n")
    lane, count, again = S.Lane(), collections.defaultdict(collections.Counter), 0
    for _ in range(2):
        for case in CASES:
            for way in WAYS if case[2] else WAYS[:1]:
                how, words = None, ""
                for more in range(2):
                    answer = lane.ask([{"role": "user", "content": asked(case, way)}], thinks=True)
                    words = lane.words if answer else ""
                    how = over(words)
                    if how is not None:
                        break
                    again += not more
                for each in (way,) if case[2] else WAYS:
                    count[each, case[0]][how] += 1
                print(json.dumps({"way": way, "kind": case[0], "right": how is (case[0] == "let off") or how is None and case[0] != "let off", "wish": case[1], "before": case[2], "ago": case[3], "now": case[4], "over": how,
                                  "answer": words[:200]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)))
    print(f"asked once more {again} times; thinking first;", dict(lane.used))


if __name__ == "__main__":
    main()
