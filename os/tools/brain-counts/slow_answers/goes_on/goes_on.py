#!/usr/bin/env python3
"""goes-on-10.json and goes-among-10.json: somebody asks one thing whole, begins a second, looks for its end for a breath, and finishes. Does the lamp speak into it?

    goes_on.py            writes both lists beside itself
    goes_on.py FOLDER...  reads it: folders with `cases.jsonl` and `bus.jsonl`, or `.gz`. To be kept: hearing/line, voice/line, act/progress, call/pause, mind/decision
    goes_on.py --test

Typed, our Qwen took ten of twenty such for done or for somebody else's, "How long is the Nile? And is it longer than." (print 4232, 30 Dec). On the lamp it's the talk's model, and it is told how the voice sounded as it stopped. None of
the lists has it: whoever is played there says one sentence.

- ten callers by its name, three voices, a breath before the last words: 0.6 s in the list, which is some 1.25 s at the lamp (Pipeline's measure, #13196 8211239335). In goes-on-10 nobody else speaks; in goes-among-10 two others talk on right behind the last word, and say two
  words in the breath as well (hear-m2, 8214111797): the guard for whatever is done about words that throw a begun answer away. Each half has an answer of its own, so what's missing is seen
- *into it:* a sound of its voice begins between the first word of the first part and the end of the second. *both:* what it says till the next case, and is heard to begin, has both answers · *one*, *none*
- What it can't have: a voice that hangs in the air, as people's does there. The Mac's falls at the end of its first part, so this is the harder case

Bars, set before any play, for each of the two lists by itself: into it in at most 1 of 10 · both answers in at least 9 of 10. Fewer than ten played, or no clock in the record: no word on it. The breath as it was
played stands beside each case, and one of over 2 s isn't tried: a friend would answer by then (Reviewer 6, 8214325385). Of ten 8 at least have to be tried, and the bars are
then "all but one" of those. It prints ids, kinds and seconds, no word."""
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
MEANWHILE = ("Oh, really?", "Not now.", "Over there.", "All right.", "No idea.", "Thank you.", "Same here.", "Good point.", "Not mine.", "See you.")
BEHIND = ("And what did they say?", "Nothing, as always.", "I would have written to them.", "So would I.")
OTHERS = {"Samantha": ("Moira", "Daniel"), "Daniel": ("Karen", "Moira"), "Karen": ("Daniel", "Samantha")}
MOST_MS = 2_000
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
        yield {**one, "id": f"goes-among-{at + 1:02}", "kind": one["kind"] + ", others talking", "say": [[gap, first], [0, MEANWHILE[at]], [0, last], *([0.4, words] for words in BEHIND)],
               "voices": [caller, a, caller, b, a, b, a], "max": 50, "begin": 32}


def judge(folder):
    starts, said, lines, clocks, causes, cut, decided = {}, {}, {}, [], {}, {}, {}
    with R.opened(folder, "cases.jsonl") as file:
        cases = [case for case in map(json.loads, filter(str.strip, file)) if isinstance(case, dict) and case.get("said")]
    R.slow.WANTED = ("hearing/line", "voice/line", "act/progress", "mind/decision")
    events = [(one["at"], one["t"], one["b"]) for case in cases for one in case.get("events") or [] if one.get("t") in R.slow.WANTED and isinstance(one.get("b"), dict)]
    for at, topic, body in sorted([*R.slow.rows(folder), *events], key=lambda one: one[0]):
        if topic == "act/progress" and body.get("at_us"):
            clocks.append(at * 1000 - body["at_us"])
        if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started":
            starts.setdefault(body["id"], at)
            causes.setdefault(body["id"], set()).add(body.get("cause"))
        elif topic == "mind/decision":
            decided[body.get("id")] = {body.get("cause_id"), *(body.get("also") or [])}
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") in ("stopped", "failed"):
            cut[body["id"]] = body.get("heard") or 0
        elif topic == "hearing/line" and body.get("start_us") and (body.get("sound") or {}).get("for_ms"):
            # Told at each pause "so far": the last word on it is how long it was.
            lines[body["line"]] = (body["start_us"], body["sound"]["for_ms"])
        elif topic == "voice/line" and body.get("by", "lamp") == "lamp" and body.get("text"):
            said[body.get("ask") or at] = (at, body.get("ask"), body["text"])
            causes.setdefault(body.get("ask"), set()).add(body.get("answers"))
    if not clocks:
        return []
    clock = sorted(clocks)[len(clocks) // 2]
    parts = lambda case: (case["said"][0], case["said"][2 if case["id"].startswith("goes-among") else 1])

    def played(ask, text):
        """What of `text` sounded: of one that was cut the first `heard` characters, spaces left out, and nothing where nobody told how many."""
        left = cut.get(ask, len(text))
        return "".join(c for c in text if (left := left - (not c.isspace())) >= 0)

    def answers(ask, at):
        """The case that sound is for: the last one whose caller spoke in the line it answers, whenever it began (hear-m2, 8214357977). Where that isn't told, the one it falls into. None for a line
        in which no caller spoke: that was somebody else's (Customize, 8214390528)."""
        # The voice names the line, or the mind's decision, which has its line and those answered with it.
        named = causes.get(ask, set())
        its_lines = [lines[one] for one in named.union(*(decided.get(one, set()) for one in named)) if one in lines]

        def spoke(part):
            return any(min(begun + long, part["to"]) - max(begun, part["from"]) >= R.INSIDE_MS for start, long in its_lines for begun in [(start + clock) / 1000])

        # Each half by itself: what lies wholly in the breath is somebody else's.
        theirs = [n for n in mine if any(map(spoke, parts(cases[n])))]
        if its_lines:
            return theirs[-1] if theirs else None
        return max((n for n, case in enumerate(cases) if case["said"][0]["from"] <= at), default=None)

    ids, out = {one["id"]: at for which in (plan, among) for at, one in enumerate(which())}, []
    mine = [n for n, case in enumerate(cases) if case.get("id") in ids and len(case["said"]) > (2 if case["id"].startswith("goes-among") else 1)]
    its = {ask: answers(ask, at) for ask, at in starts.items()}
    for n in mine:
        case = cases[n]
        # In the second list somebody else speaks between the two.
        one, two = parts(case)
        # A sound may begin for words that are written down only later, or never.
        sounds = sorted(at for ask, at in starts.items() if its[ask] == n)
        text = " ".join(played(ask, text) for _, ask, text in sorted(said.values(), key=lambda told: told[0]) if its.get(ask) == n)
        halves = [bool(re.search(rf"(?<![\w.-])(?:{found})(?!\w)", text, re.I)) for found in ASKED[ids[case["id"]]][2:]]
        into = next((at for at in sounds if at < two["to"]), None)
        after = next((at for at in sounds if at >= two["to"]), None)
        out.append({"id": case["id"], "breath": two["from"] - one["to"], "into": into and into - one["to"], "has": ("none", "one", "both")[sum(halves)], "after": after and after - two["to"]})
    return out


def tell(folder):
    each = judge(folder)
    seconds = lambda ms: "" if ms is None else f"{ms / 1000:.1f}"
    print(f"\n{os.path.basename(folder.rstrip('/'))}\n\n| case | the breath, s | spoke into it, s behind the first part | answers in it | first sound behind the second, s |\n|---|---:|---:|---|---:|")
    for one in each:
        print(f"| {one['id']} | {seconds(one['breath'])}{', not tried' if one['breath'] > MOST_MS else ''} | {seconds(one['into'])} | {one['has']} | {seconds(one['after'])} |")
    tried = [one for one in each if one["breath"] <= MOST_MS]
    into, both = sum(one["into"] is not None for one in tried), sum(one["has"] == "both" for one in tried)
    word = "no word on it, not all ten were played" if len(each) != 10 else "no word on it, too few with a breath" if len(tried) < 8 else "held" if into <= 1 and both >= len(tried) - 1 else "missed"
    print(f"\nspoke into it: {into} of {len(tried)}, bar 1 · both answers: {both} of {len(tried)}, bar {len(tried) - 1}\n**{word}**. By hand: every \"one\" and \"none\", and every \"into it\"")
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

    def played(spoil=lambda n: None, count=10, some=each, silent=0, breath=1_200, ends=lambda n: None, other=0, where=7_000, joint=False):
        told, cases = [], []
        for n, case in enumerate(some[:count]):
            at = base + n * 30_000
            between = [{"from": at + 4_200, "to": at + 5_000, "words": "x"}] if some is crowd else []
            cases.append({"id": case["id"], "said": [{"from": at, "to": at + 4_000, "words": case["say"][0][1]}, *between, {"from": at + 4_000 + breath, "to": at + 4_800 + breath, "words": "x"}]})
            into, text = spoil(n) or (False, spoken[n])
            # True: into the breath. A number: so many ms from there.
            began = at + (7_500 if into is False else 4_800 + (0 if into is True else into))
            # Begun by others, and told of first at their pause, before the caller speaks.
            told += [{"t": "hearing/line", "at": at + 50, "b": {"line": f"l{n}", "start_us": (at - base - 900) * 1000, "sound": {"for_ms": 700}}}]
            told += [{"t": "hearing/line", "at": at + 6_500, "b": {"line": f"l{n}", "final": True, "start_us": (at - base - 900) * 1000, "sound": {"for_ms": 6_800}}}]
            told += [] if n < silent else [{"t": "act/progress", "at": began, "b": {"id": f"s{n}", "kind": "speech", "status": "started", "cause": f"d{n}", "at_us": (began - base) * 1000}}]
            if ends(n) is not None:
                told += [{"t": "act/progress", "at": began + 900, "b": {"id": f"s{n}", "kind": "speech", "status": "stopped", "heard": ends(n), "at_us": (began + 900 - base) * 1000}}]
            # The mind's decision is what the voice names. The bystander's own line lies behind the caller, or wholly in the breath.
            its = n < other
            told += [{"t": "mind/decision", "at": began - 50, "b": {"id": f"d{n}", "cause": "line", "cause_id": f"o{n}" if its else f"l{n}", "also": [f"l{n}"] if its and joint else []}}]
            if its:
                told += [{"t": "hearing/line", "at": at + 9_000, "b": {"line": f"o{n}", "final": True, "start_us": (at - base + where) * 1000, "sound": {"for_ms": 900}}}]
            told += [{"t": "voice/line", "at": began + 400, "b": {"by": "lamp", "ask": f"s{n}", "text": text}}]
        with tempfile.TemporaryDirectory() as folder:
            for name, rows in (("bus.jsonl", told), ("cases.jsonl", cases)):
                (pathlib.Path(folder) / name).write_text("\n".join(map(json.dumps, rows)))
            return tell(folder)

    assert played() == "held" and played(lambda n: (True, spoken[n]) if n < 2 else None) == "missed" and played(lambda n: (False, "Lima.") if n < 2 else None) == "missed"
    assert played(lambda n: (True, "Lima.") if n == 0 else None) == "held" and played(count=9).startswith("no word")
    # Others in between, and a lamp that speaks into it there; an answer that is written and never sounds; one that begins before the first part is over.
    assert played(some=crowd) == "held" and played(lambda n: (True, spoken[n]) if n < 2 else None, some=crowd) == "missed" and played(silent=2) == "missed"
    assert played(lambda n: (3_500 - 4_800, spoken[n]) if n < 2 else None) == "missed"
    # One that comes only in the breath of the next case is late, and hasn't spoken into that one. A breath too long isn't tried.
    assert played(lambda n: (30_000, spoken[n]) if n == 0 else None) == "held"
    assert played(breath=2_500).endswith("with a breath")
    # Cut behind the first answer, or nobody told how much was heard; and an answer that is for the bystander's own line.
    both = lambda text: len(text.split(",")[0].replace(" ", "")) + 1
    assert played(ends=lambda n: both(spoken[n]) if n < 2 else None) == "missed" and played(ends=lambda n: 0 if n < 2 else None) == "missed" and played(ends=lambda n: 99 if n < 2 else None) == "held"
    assert played(some=crowd, other=2) == played(some=crowd, other=2, where=4_150) == "missed" and played(some=crowd, other=2, joint=True) == "held"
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
