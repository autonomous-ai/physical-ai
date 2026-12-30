#!/usr/bin/env python3
"""goes-on-10.json and goes-among-10.json: somebody asks one thing whole, begins a second, looks for its end for a breath, and finishes. Does the lamp speak into it?

    goes_on.py            writes both lists beside itself
    goes_on.py FOLDER...  reads it: folders with `cases.jsonl` and `bus.jsonl`, or `.gz`. To be kept: voice/line, act/progress, call/pause
    goes_on.py --test

Typed, our Qwen took ten of twenty such for done or for somebody else's, "How long is the Nile? And is it longer than." (print 4232, 30 Dec). On the lamp it's the talk's model, and it is told how the voice sounded as it stopped. None of
the lists has it: whoever is played there says one sentence.

- ten callers by its name, three voices, a breath before the last words: 0.6 s in the list, which is some 1.25 s at the lamp (Pipeline's measure, #13196 8211239335). In goes-on-10 nobody else speaks; in goes-among-10 two others talk on right behind the last word, and say one
  sentence in the breath as well (hear-m2, 8214111797): the guard for whatever is done about words that throw a begun answer away. Each half has an answer of its own, so what's missing is seen
- *into it:* a sound of its voice begins between the first word of the first part and the end of the second. *both:* what it says till the next case, and is heard to begin, has both answers · *one*, *none*
- What it can't have: a voice that hangs in the air, as people's does there. The Mac's falls at the end of its first part, so this is the harder case

Bars, set before any play, for each of the two lists by itself: into it in at most 1 of 10 · both answers in at least 9 of 10. Fewer than ten played, or no clock in the record: no word on it. It prints ids, kinds and seconds, no word."""
import json
import os
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent)]
import right as R

# What they say before the breath and after it, and what an answer to each half has in it.
ASKED = [("What is the capital of Peru? And what is the capital of", "Norway?", r"lima", r"oslo"), ("How many legs does a spider have? And how many does a", "bee have?", r"8|eight", r"6|six"),
         ("What is seven times eight? And what is half of", "thirty?", r"56|fifty[- ]six", r"15|fifteen"), ("Who painted the Mona Lisa? And who wrote", "Romeo and Juliet?", r"leonardo|da vinci", r"shakespeare"),
         ("What comes after Thursday? And what comes after", "March?", r"friday", r"april"), ("What do bees make? And what do you get when you freeze", "water?", r"honey", r"ice"),
         ("What is the opposite of hot? And the opposite of", "early?", r"cold", r"late"), ("How many minutes are in an hour? And how many hours are in", "a day?", r"60|sixty", r"24|twenty[- ]four"),
         ("What colour is a ripe banana? And what colour is", "grass?", r"yellow", r"green"), ("What is a baby cat called? And what do you call a baby", "sheep?", r"kitten", r"lamb")]
# What another says in the breath, and what two say behind the last word.
MEANWHILE = ("The bus was late again.", "I left it on the table.", "He never told me that.", "Is that yours?", "We could go on Friday.", "They moved the desk.", "It rained all night.", "Ask her, then.", "That was my last one.", "Not before lunch.")
BEHIND = ("And what did they say?", "Nothing, as always.", "I would have written to them.", "So would I.")
OTHERS = {"Samantha": ("Moira", "Daniel"), "Daniel": ("Karen", "Moira"), "Karen": ("Daniel", "Samantha")}
VOICES, BREATH_S = ("Samantha", "Daniel", "Karen"), 0.6


def plan():
    for at, (first, last, _, _) in enumerate(ASKED):
        yield {"id": f"goes-on-{at + 1:02}", "row": "It answers without a wait", "kind": "a whole sentence, then half of one, a breath, and the rest", "want": "nothing before they are through, then both answers", "say": [[0.3, f"Hey Lamp, {first[0].lower()}{first[1:]}"],
               [BREATH_S, last]], "voice": VOICES[at % 3], "max": 40, "quiet": 4, "begin": 20, "rest": True}


def among():
    for at, one in enumerate(plan()):
        caller = one.pop("voice")
        a, b = OTHERS[caller]
        (gap, first), (_, last) = one["say"]
        yield {**one, "id": f"goes-among-{at + 1:02}", "kind": one["kind"] + ", others talking", "say": [[gap, first], [0.2, MEANWHILE[at]], [0.2, last], *([0.4, words] for words in BEHIND)],
               "voices": [caller, a, caller, b, a, b, a], "max": 50, "begin": 32}


def judge(folder):
    starts, said, clock = {}, {}, False
    with R.opened(folder, "cases.jsonl") as file:
        cases = [case for case in map(json.loads, filter(str.strip, file)) if isinstance(case, dict) and case.get("said")]
    R.slow.WANTED = ("voice/line", "act/progress")
    events = [(one["at"], one["t"], one["b"]) for case in cases for one in case.get("events") or [] if one.get("t") in R.slow.WANTED and isinstance(one.get("b"), dict)]
    for at, topic, body in sorted([*R.slow.rows(folder), *events], key=lambda one: one[0]):
        clock = True
        if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started":
            starts.setdefault(body["id"], at)
        elif topic == "voice/line" and body.get("by", "lamp") == "lamp" and body.get("text"):
            said[body.get("ask") or at] = (at, body.get("ask"), body["text"])
    ids, out = {one["id"]: at for which in (plan, among) for at, one in enumerate(which())}, []
    for n, case in enumerate(cases):
        if case.get("id") not in ids or len(case["said"]) < 2:
            continue
        # In the second list somebody else speaks between the two.
        one, two = case["said"][0], case["said"][2 if case["id"].startswith("goes-among") else 1]
        until = cases[n + 1]["said"][0]["from"] if n + 1 < len(cases) else float("inf")
        # A sound may begin for words that are written down only later, or never.
        sounds = sorted(at for at in starts.values() if one["from"] <= at < until)
        text = " ".join(text for at, ask, text in sorted(said.values(), key=lambda told: told[0]) if ask in starts and one["from"] <= starts[ask] < until)
        halves = [bool(re.search(rf"(?<![\w.-])(?:{found})(?!\w)", text, re.I)) for found in ASKED[ids[case["id"]]][2:]]
        into = next((at for at in sounds if at < two["to"]), None)
        after = next((at for at in sounds if at >= two["to"]), None)
        out.append({"id": case["id"], "into": into and into - one["to"], "has": ("none", "one", "both")[sum(halves)], "after": after and after - two["to"]})
    return out if clock else []


def tell(folder):
    each = judge(folder)
    seconds = lambda ms: "" if ms is None else f"{ms / 1000:.1f}"
    print(f"\n{os.path.basename(folder.rstrip('/'))}\n\n| case | spoke into it, s behind the first part | answers in it | first sound behind the second, s |\n|---|---:|---|---:|")
    for one in each:
        print(f"| {one['id']} | {seconds(one['into'])} | {one['has']} | {seconds(one['after'])} |")
    into, both = sum(one["into"] is not None for one in each), sum(one["has"] == "both" for one in each)
    word = "no word on it, not all ten were played" if len(each) != 10 else "held" if into <= 1 and both >= 9 else "missed"
    print(f"\nspoke into it: {into} of {len(each)}, bar 1 · both answers: {both} of {len(each)}, bar 9\n**{word}**. By hand: every \"one\" and \"none\"")
    return word


def test():
    each = list(plan())
    assert len({one["id"] for one in each}) == 10 and all(one["say"][1][0] == BREATH_S and one["say"][0][1].startswith("Hey Lamp, ") and one["say"][0][1][-1].isalpha() and one["say"][1][1].endswith("?") for one in each)
    for first, last, one, two in ASKED:
        assert not re.search(rf"\b(?:{one}|{two})\b", f"{first} {last}", re.I), first
    spoken = ["Lima, and Oslo.", "Eight, and a bee has six.", "56, and 15.", "Leonardo da Vinci, and Shakespeare.", "Friday, and April.", "Honey, and ice.", "Cold, and late.", "Sixty, and 24.", "Yellow, and green.", "A kitten, and a lamb."]
    base = 1_798_000_000_000

    crowd = list(among())
    assert [len(one["say"]) == len(one["voices"]) == 7 and one["voices"][0] == one["voices"][2] and one["voices"].count(one["voices"][0]) == 2 for one in crowd] == [True] * 10
    assert all(one["say"][0][1] == two["say"][0][1] and one["say"][1][1] == two["say"][2][1] for one, two in zip(each, crowd))

    def played(spoil=lambda n: None, count=10, some=each, silent=False):
        told, cases = [], []
        for n, case in enumerate(some[:count]):
            at = base + n * 30_000
            between = [{"from": at + 4_200, "to": at + 5_000, "words": "x"}] if some is crowd else []
            cases.append({"id": case["id"], "said": [{"from": at, "to": at + 4_000, "words": case["say"][0][1]}, *between, {"from": at + 5_200, "to": at + 6_000, "words": "x"}]})
            into, text = spoil(n) or (False, spoken[n])
            # True: into the breath. A number: so many ms from there.
            began = at + (7_500 if into is False else 4_800 + (0 if into is True else into))
            told += [] if silent else [{"t": "act/progress", "at": began, "b": {"id": f"s{n}", "kind": "speech", "status": "started"}}]
            told += [{"t": "voice/line", "at": began + 400, "b": {"by": "lamp", "ask": f"s{n}", "text": text}}]
        with tempfile.TemporaryDirectory() as folder:
            for name, rows in (("bus.jsonl", told), ("cases.jsonl", cases)):
                (pathlib.Path(folder) / name).write_text("\n".join(map(json.dumps, rows)))
            return tell(folder)

    assert played() == "held" and played(lambda n: (True, spoken[n]) if n < 2 else None) == "missed" and played(lambda n: (False, "Lima.") if n < 2 else None) == "missed"
    assert played(lambda n: (True, "Lima.") if n == 0 else None) == "held" and played(count=9).startswith("no word")
    # Others in between, and a lamp that speaks into it there; an answer that is written and never sounds; one that begins before the first part is over.
    assert played(some=crowd) == "held" and played(lambda n: (True, spoken[n]) if n < 2 else None, some=crowd) == "missed" and played(silent=True) == "missed"
    assert played(lambda n: (3_500 - 4_800, spoken[n]) if n < 2 else None) == "missed"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        for folder in sys.argv[1:]:
            tell(folder)
    else:
        for name, which in (("goes-on-10", plan), ("goes-among-10", among)):
            (HERE / f"{name}.json").write_text("[\n" + ",\n".join(json.dumps(one) for one in which()) + "\n]\n")
