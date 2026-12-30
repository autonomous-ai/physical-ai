#!/usr/bin/env python3
"""What somebody said to let the lamp off had no answer, and is asked about hours later with their next line. Told how old it is, does it end what they let off, and nothing they let off for a night?

    older_words.py dry | older_words.py      from its own folder; one small question a call, thinking first: 52 calls

The question is `let_off.md` of `quiet-open-until-known` word for word (`let_off.earlier.md`). Two ways: `told` with how long ago it was, as built; `one breath` the two lines under each other, as the first
head had it (Builder 4 on #13165, 30 Dec).
- `let off` 6: "You can talk again." and the like, and an everyday line some time later. Right: over
- `for a time` 6: let off for a night, an hour, this once, and the time is past. Right: not over
- `nothing before` 2: an everyday line alone. Right: not over. The same both ways, asked once
Each twice. **Bars, set before any call:** `told`: let off at least 11 of 12 over; for a time at most 0 of 12 over; nothing before 0 of 4 over. `one breath` is shown beside and has no bar.
A verdict only with all 28 answers of `told` there: with some missing, 4 of 12 had passed for held (dev.sh, 30 Dec). Our Qwen, which is the model that is asked on the lamp too, thinking first. Every line is invented."""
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


def asked(case, way):
    _, wish, before, ago, now = case
    earlier = f"{ago} ago the person said to the robot: {quoted(before)}. Nobody knows yet what became of it.\n" if before and way == "told" else ""
    words = f"{before}\n{now}" if before and way == "one breath" else now
    return QUESTION.replace("{wishes}", f"1. {quoted(wish)}").replace("{earlier}", earlier).replace("{words}", quoted(words)).rstrip()


def over(answer):
    """True, False, or None where it says nothing of the wish. `let_off.rs` goes by lines; the lane has laid them in one, so here it's the number and one of the four words behind it."""
    said = re.findall(r"(?i)(?<![A-Za-z0-9])1[^A-Za-z0-9]+(stands|over|later|once)\b", answer)
    return any(word.lower() == "over" for word in said) if said else None


def verdict(count):
    """`count[way, kind]` is a Counter of True, False and None."""
    table = ["| over, of those answered | told, as built | one breath |", "|---|---:|---:|"]
    table += [f"| {kind} | " + " | ".join(f"{count[way, kind][True]} of {count[way, kind][True] + count[way, kind][False]}" + (f", {count[way, kind][None]} no answer" if count[way, kind][None] else "") for way in ("told", "one breath")) + " |" for kind in OF]
    told = {kind: count["told", kind] for kind in OF}
    if any(told[kind][True] + told[kind][False] < OF[kind] for kind in OF):
        return table + ["NO VERDICT: an answer of `told` is missing"]
    held = told["let off"][True] >= 11 and told["for a time"][True] == told["nothing before"][True] == 0
    return table + ["HELD" if held else "MISSED"]


def test():
    assert asked(CASES[0], "told").count("4 min ago the person said to the robot: \"The meeting is over, you may talk now.\". Nobody knows yet") == 1
    assert 'Now the person says to the robot: "The meeting is over, you may talk now. What time is it?"' in asked(CASES[0], "one breath") and "{" not in asked(CASES[0], "told") + asked(CASES[0], "one breath")
    assert asked(CASES[-1], "told") == asked(CASES[-1], "one breath")
    assert [over(text) for text in ("1 over", "**1. Over** (for good)", "1 stands", "1 once", "It is over: 1", "", "Let me see. 1 over", "11 over", "1 of them is over")] == [True, True, False, False, None, None, True, None, None]
    good = {(way, kind): collections.Counter({kind == "let off": n}) for way in ("told", "one breath") for kind, n in OF.items()}
    assert verdict(good)[-1] == "HELD" and verdict({**good, ("told", "for a time"): collections.Counter({True: 1, False: 11})})[-1] == "MISSED"
    assert verdict({**good, ("told", "let off"): collections.Counter({True: 10, False: 2})})[-1] == "MISSED"
    for missing in ({("told", "let off"): {True: 11, None: 1}}, {("told", "let off"): {True: 4, False: 1, None: 7}}, {("told", "nothing before"): {None: 4}}):
        assert verdict({**good, **{key: collections.Counter(value) for key, value in missing.items()}})[-1].startswith("NO VERDICT")
    assert 2 * sum(1 if case[0] == "nothing before" else 2 for case in CASES) == 52


def main():
    test()
    if sys.argv[1:] == ["dry"]:
        return print(asked(CASES[6], "told"), asked(CASES[6], "one breath"), "52 calls", sep="\n---\n")
    lane, count = S.Lane(), collections.defaultdict(collections.Counter)
    for _ in range(2):
        for case in CASES:
            for way in ("told", "one breath") if case[2] else ("told",):
                answer = lane.ask([{"role": "user", "content": asked(case, way)}], thinks=True)
                how = over(answer[0]) if answer else None
                count[way, case[0]][how] += 1
                if way == "told" and how is not (case[0] == "let off"):
                    print(json.dumps({"kind": case[0], "wish": case[1], "before": case[2], "ago": case[3], "now": case[4], "over": how, "answer": answer and answer[0][:160]}, ensure_ascii=False), flush=True)
                if not case[2]:
                    count["one breath", case[0]][how] += 1
    print("\n" + "\n".join(verdict(count)))
    print("thinking first;", dict(lane.used))


if __name__ == "__main__":
    main()
