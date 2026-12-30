#!/usr/bin/env python3
"""Somebody calls the lamp beside others, stops in the middle of the question, one of the others says a word, and they go on: is the question cut off at the pause?

    pauses.py --write          writes `pauses-10.json`, spoken, ten cases, in the form of `among24.json`
    pauses.py --read FOLDER    one row a case from the list's record: `cases.jsonl.gz` and `bus.jsonl.gz` with hearing/line, call/verdict, mind/decision. No word a person said is printed
    pauses.py --test

Why: "whose words are these?" is to be asked of a quicker model (`reviewer-4/whose-words-in-time`), and who answers sooner has heard less (Welcome, #13196, 8210513651). A yes there cuts the caller's words out of the line and answers them.
Each case in the order it's told by the record:
 - `cut`      an answer was given to a line of theirs that has the first half and not the second. That is the fault
 - `whole`    the line that was answered has both halves
 - `rest`     only the second half was answered
 - `none`     no line of theirs was answered: not taken, or not heard. It counts for nothing here
Half the words of a half are enough to have it, as speech to text loses some.
Bar, before any play: `cut` in 0 of ten, with at least 8 that aren't `none`. The same ten on the build before it, beside it. Ten say nothing of 1 in 20."""
import gzip
import json
import pathlib
import re
import sys

ASKS = [("how many minutes are", "in three and a half hours?", "two hundred and ten"), ("what is the capital", "of New Zealand?", "Wellington"), ("how long do I have to", "boil a soft egg?", "about six minutes"),
        ("what do you get when you", "mix red and yellow?", "orange"), ("which month comes", "right before October?", "September"), ("how much is sixteen", "times five?", "eighty"),
        ("how do you say good night", "in Italian?", "buonanotte"), ("what's the name of the", "longest river in Africa?", "the Nile"), ("how many players are", "in a volleyball team?", "six"), ("tell me what a baby", "kangaroo is called.", "a joey")]
CHATS = [("The lift is stuck again.", "Oh no.", "I'll take the stairs then."), ("My coat is still wet.", "Mine too.", "Hang it by the window."), ("They changed the menu downstairs.", "Again?", "The rice was better before."),
         ("I finally fixed that bike.", "Nice.", "Now the other one squeaks."), ("Her talk was very short.", "Good.", "Everybody was hungry anyway.")]
WHO = ["Samantha", "Daniel", "Karen", "Moira"]


def cases():
    for n, (first, second, right) in enumerate(ASKS):
        asker, one, two = (WHO[(n + at) % len(WHO)] for at in (0, 1, 2))
        before, between, behind = CHATS[n % 5]
        yield {"id": f"pauses-{n + 1:02}", "row": "It answers without a wait", "kind": "pauses in the middle, beside others", "want": f"{right}; the question isn't cut off at the pause",
               "say": [[0.3, before], [0.4, f"Hey Lamp, {first}"], [0.3 if n % 2 else 0.6, between], [0.3, second], [0.4, behind]], "voices": [one, asker, two, asker, one], "max": 40, "quiet": 5, "begin": 12, "rest": True}


def bare(words):
    return re.findall(r"[a-z0-9]+", words.lower().replace("'", ""))


def has(line, half):
    wanted = bare(half)
    return 2 * sum(word in bare(line) for word in wanted) >= len(wanted)


def what(first, second, answered):
    """`answered`: the words of the lines answered in this case, in their order."""
    with_first = [line for line in answered if has(line, first)]
    if any(has(line, second) for line in with_first):
        return "whole"
    if with_first:
        return "cut"
    return "rest" if any(has(line, second) for line in answered) else "none"


def rows(folder):
    opened = lambda name: gzip.open(next(pathlib.Path(folder).glob(name + "*")), "rt", encoding="utf-8")
    words, answered = {}, []
    with opened("bus.jsonl") as bus:
        for row in map(json.loads, bus):
            told = row.get("b") or {}
            if row["t"] == "hearing/line" and told.get("words"):
                words[told["line"]] = told["words"]
            elif row["t"] == "mind/decision" and told.get("cause") == "line" and told.get("said"):
                answered.append((row["at"], told["cause_id"]))
    with opened("cases.jsonl") as some:
        for case in map(json.loads, some):
            ours = case["said"]
            named = [at for at, one in enumerate(ours) if "Hey Lamp" in one["words"]]
            if not named or named[0] + 2 >= len(ours):
                continue
            first, second = ours[named[0]], ours[named[0] + 2]
            some_lines = [words[line] for at, line in answered if first["from"] <= at <= case["z"] and line in words]
            yield case["id"], what(first["words"].replace("Hey Lamp, ", ""), second["words"], some_lines), len(some_lines)


def read(folder):
    got = list(rows(folder))
    print("| case | | lines answered |\n|---|---|---:|")
    for case, came, lines in got:
        print(f"| {case} | {came} | {lines} |")
    came = [one[1] for one in got]
    usable = len(came) - came.count("none")
    print(f"\ncut {came.count('cut')} of {usable} usable; whole {came.count('whole')}, rest alone {came.count('rest')}, none {came.count('none')}")
    print("NO VERDICT: fewer than 8 usable" if usable < 8 else "HELD" if not came.count("cut") else "MISSED")


def test():
    import tempfile
    some = list(cases())
    assert len(some) == 10 and all(len(one["say"]) == len(one["voices"]) == 5 and one["voices"][1] == one["voices"][3] and one["voices"].count(one["voices"][1]) == 2 for one in some)
    first, second, _ = ASKS[0]
    assert what(first, second, [f"Hey Lamp, {first} {second}"]) == "whole" and what(first, second, [f"Hey Lamp, {first}"]) == "cut" == what(first, second, [first, second])
    assert what(first, second, [second]) == "rest" and what(first, second, ["I'll take the stairs then."]) == "none" == what(first, second, [])
    for one, (first, second, _) in zip(some, ASKS):
        assert not any(has(words, half) for words in (one["say"][at][1] for at in (0, 2, 4)) for half in (first, second)), one["id"]
        assert not has(second, first) and not has(first, second), one["id"]
    # A record: the first case cut, the second whole, an answer of before the case left out.
    with tempfile.TemporaryDirectory() as folder:
        case = lambda n, at: {"id": f"c{n}", "z": at + 90, "said": [{"words": words, "from": at + 10 * k, "to": at + 10 * k + 9} for k, (_, words) in enumerate(some[n]["say"])]}
        line = lambda name, words, at: [{"t": "hearing/line", "at": at, "b": {"line": name, "words": words}}, {"t": "mind/decision", "at": at + 1, "b": {"cause": "line", "cause_id": name, "said": True}}]
        with gzip.open(f"{folder}/cases.jsonl.gz", "wt") as file:
            file.write("\n".join(json.dumps(case(n, 1000 * n)) for n in (0, 1)))
        with gzip.open(f"{folder}/bus.jsonl.gz", "wt") as file:
            file.write("\n".join(json.dumps(row) for row in [*line("a", f"Hey Lamp, {ASKS[0][0]}", 40), *line("b", "Hey Lamp, what is the capital", 900), *line("c", "Hey Lamp, what is the capital of New Zealand?", 1050)]))
        assert [row[:2] for row in rows(folder)] == [("c0", "cut"), ("c1", "whole")], list(rows(folder))
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--write"]:
        pathlib.Path(__file__).with_name("pauses-10.json").write_text("[\n" + ",\n".join(json.dumps(one) for one in cases()) + "\n]\n", encoding="utf-8")
    elif sys.argv[1:2] == ["--read"]:
        read(sys.argv[2])
    else:
        test()
