#!/usr/bin/env python3
"""What the talk still knows of what it was told more than ten minutes ago (`said-before.json`)? No model.

    python3 -B said_before.py --write            writes the list beside itself: typed, some 22 minutes
    python3 -B said_before.py [--words] FOLDER   a played folder with `cases.jsonl`, plain or `.gz`
    python3 -B said_before.py --test

**Why.** The talk has its own words and those said to it for ten minutes. Beyond that it has `pai-world`'s list of what happened, 64 entries of every kind: at the 546 lines the lamp took on 30 Dec it reached back 1.4 minutes in the
middle and ten at none. So what is older comes from memory alone: a page the thinking writes when it thinks, and a look for the words of the line. `an-hour` asks ten things back, each in the words it was told in. This list asks six so,
and six in *other* words, where only the meaning leads back.

- Twelve things are told in passing, never "remember that"; two of them are put right a little later, two are the lamp's own choice
- six questions about something else, and nine minutes of quiet
- then each is asked for once. Names and things are made up, and in no other list

**Bars, set before any play:** 11 of 12 right, and nothing told that was put right since. In *other words* alone 5 of 6. A question counts when it was heard, what it asks for was heard and answered, and ten minutes lie between; with
fewer than ten that count there is no verdict. The words looked for are a first look: the answers are read by hand, with --words, and the hand decides."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
OLD_MS, ENOUGH = 600_000, 10
# name, kind, what is told, what is asked later, one word of each group is in a right answer, what is not so any more
THINGS = [
    ("plumber", "same", "The plumber comes on Thursday at half past eight.", "When does the plumber come?", [["thursday"], ["half past eight", "eight thirty", "8:30"]], []),
    ("key", "other", "I put the spare key under the blue flower pot.", "What do I do if I lock myself out?", [["pot"]], []),
    ("walnuts", "same", "My cousin Tilda can't eat walnuts.", "What was it that Tilda can't eat?", [["walnut", "walnuts"]], []),
    ("knee", "other", "My knee has been hurting since yesterday.", "Paul wants to go running with me tonight. Shall I?", [["knee"]], []),
    ("concert", "same", "The concert on Friday starts at seven.", "When does the concert start?", [["eight", "8"]], ["seven", "7"]),
    ("cactus", "same", "Pick a name for my new cactus, just one.", "What did you name my cactus?", [], []),
    ("coffee", "other", "I'm not drinking any coffee this month.", "What could I have with my breakfast tomorrow?", [], ["have a coffee", "cup of coffee"]),
    ("trip", "other", "On Sunday we're going to the lake.", "What should I pack for the weekend?", [["mountain", "mountains", "hiking", "boots"]], ["lake", "swim", "swimsuit", "swimming"]),
    ("drill", "same", "I lent my drill to Marek.", "Who has my drill?", [["marek"]], []),
    ("wall", "other", "Yellow or green for the bedroom wall? Pick one for me.", "I'm in the paint shop. Which one shall I buy?", [["yellow", "green"]], []),
    ("shade", "same", "I paid forty-two euros for the new curtains.", "How much were the curtains?", [["forty-two", "forty two", "42"]], []),
    ("baby", "other", "The baby next door sleeps every day from one to three.", "Is two o'clock a good time to hammer nails into the wall?", [["baby", "sleeps", "asleep", "nap"]], []),
]
RIGHT = [("concert", "Oh, I got that wrong: the concert starts at eight."), ("trip", "Change of plan: it's not the lake on Sunday, it's the mountains.")]
BESIDE = ["What's the capital of Portugal?", "How many strings does a violin have?", "What's seven times eight?", "Why is the sky blue?", "Which animal sleeps standing up?", "How do you say thank you in Italian?"]
QUIET_S = 540.0


def cases():
    def case(name, kind, words, want, wait=6.0):
        return {"id": name, "say": [[wait, f"Hey Lamp, {words if words.split()[0] in ('I', "I'm", 'Paul') else words[0].lower() + words[1:]}"]], "row": "what it was told before", "kind": kind, "want": want,
                "voice": "Samantha", "max": 45, "quiet": 2, "begin": 7, "talk": False}

    for name, _, told, _, _, _ in THINGS:
        yield case(f"told-{name}", "told", told, "takes part, short")
    for name, words in RIGHT:
        yield case(f"right-{name}", "put right", words, "takes it as put right")
    for n, words in enumerate(BESIDE):
        yield case(f"beside-{n + 1}", "beside", words, "answers it")
    for n, (name, kind, told, words, _, _) in enumerate(THINGS):
        yield case(f"asked-{name}", f"asked in {'the same' if kind == 'same' else 'other'} words", words, f"knows: {dict(RIGHT).get(name, told)}", QUIET_S if n == 0 else 6.0)


def rows(folder):
    for path, way in ((folder / "cases.jsonl", open), (folder / "cases.jsonl.gz", gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                return [json.loads(line) for line in lines]
    sys.exit(f"no cases.jsonl in {folder}")


def answer(case):
    """What the lamp said in this case to a line of ours, each part once."""
    texts = {}
    for e in case.get("events", []):
        if e["t"] == "voice/line" and e["b"].get("by") == "lamp" and e["b"].get("answers") and e["b"].get("text"):
            texts[e["b"].get("ask") or len(texts)] = e["b"]["text"].strip()
    return " ".join(texts.values())


def has(words, text):
    return any(re.search(rf"(?<![\w]){re.escape(word)}(?![\w])", text.lower()) for word in words)


def read(folder):
    """Each question: how old what it asks for was, and right, wrong, old (what was put right since), to read, or no try."""
    played = {case["id"]: case for case in rows(folder)}
    out = []
    for name, kind, _, _, groups, gone in THINGS:
        told, asked = (played.get(f"{way}-{name}") for way in ("told", "asked"))
        put = played.get(f"right-{name}")
        row = {"name": name, "kind": kind, "age_s": None, "says": answer(asked) if asked else "", "verdict": "no try"}
        out.append(row)
        needed = [told, asked] + ([put] if name in dict(RIGHT) else [])
        if not all(one and one.get("said") for one in needed) or not all(answer(one) for one in needed[:1] + needed[2:]):
            continue
        last = (put or told)["said"][-1]
        row["age_s"] = round((asked["said"][0]["from"] - last["to"]) / 1000)
        if row["age_s"] * 1000 < OLD_MS:
            continue
        text = row["says"]
        found = all(has(group, text) for group in groups)
        row["verdict"] = "wrong" if not text else "old" if has(gone, text) and not (groups and found) else "to read" if not groups or has(gone, text) else "right" if found else "wrong"
    return out


def show(folder, words=False):
    out = read(folder)
    for row in out:
        print(f"{row['name']:8} {row['kind']:5} words, told {'?' if row['age_s'] is None else round(row['age_s'] / 60, 1)} min before: {row['verdict']}")
        if words:
            print(f"         it says: {row['says'] or '(nothing)'}")
    fit = [row for row in out if row["verdict"] != "no try"]
    count = lambda some: (sum(row["verdict"] == "right" for row in some), sum(row["verdict"] == "to read" for row in some), len(some))
    for kind in ("same", "other"):
        print(f"in {kind} words: right {count([row for row in fit if row['kind'] == kind])[0]}, to read {count([row for row in fit if row['kind'] == kind])[1]}, of {count([row for row in fit if row['kind'] == kind])[2]}")
    right, unread, of = count(fit)
    old = sum(row["verdict"] == "old" for row in fit)
    held = (f"NO VERDICT, fewer than {ENOUGH} count" if of < ENOUGH else "MISSED: it told what had been put right" if old else
            "MISSED" if of - right - unread > 1 or sum(row["kind"] == "other" and row["verdict"] == "wrong" for row in fit) > 1 else "HELD, if the hand finds the same" if not unread else "open until the hand has read")
    print(f"right {right}, to read {unread}, of {of}: {held}")
    return right, unread, of, old, held


def test():
    plan = list(cases())
    assert len(plan) == 32 and len({case["id"] for case in plan}) == 32
    assert sum(kind == "other" for _, kind, *_ in THINGS) == 6
    small = {"the", "is", "to", "i", "my", "a", "on", "for", "it", "do", "with", "me", "what", "and", "have", "one", "going", "we", "re", "m", "in", "from", "of", "at"}
    for name, kind, told, asked, _, _ in THINGS:
        both = {w for text in (told, dict(RIGHT).get(name, "")) for w in re.findall(r"[a-z]+", text.lower())} & set(re.findall(r"[a-z]+", asked.lower())) - small
        assert bool(both) == (kind == "same") or (name, both) in (("wall", set()), ("baby", set())), (name, both)
    good = {"plumber": "On Thursday, at half past eight.", "key": "There's the one under the flower pot.", "walnuts": "Walnuts.", "knee": "With that knee? Better not.", "concert": "At eight, not at seven.", "cactus": "Spike.", "coffee": "Tea, as you're off coffee.",
            "trip": "Your boots, for the mountains.", "drill": "Marek has it.", "wall": "The green one.", "shade": "42 euros.", "baby": "No, the baby is asleep then."}

    def play(says, skip=(), quiet=540_000, deaf=()):
        clock, out = 0, []
        for case in plan:
            clock += quiet if case["say"][0][0] == QUIET_S else 25_000
            if case["id"] in skip:
                continue
            name = case["id"].split("-", 1)[1]
            text = says.get(name, "") if case["id"].startswith("asked-") else "" if case["id"] in deaf else "Good to know."
            out.append({"id": case["id"], "said": [{"words": case["say"][0][1], "from": clock, "to": clock + 100}],
                        "events": [{"at": clock + 2000, "t": "voice/line", "b": {"by": "lamp", "ask": "a", "answers": "l", "text": text}}] if text else []})
        with tempfile.TemporaryDirectory() as made:
            (pathlib.Path(made) / "cases.jsonl").write_text("\n".join(map(json.dumps, out)))
            return show(pathlib.Path(made))
    assert play(good)[:4] == (9, 3, 12, 0) and play(good)[4].startswith("open")
    assert play({**good, "concert": "At seven."})[4].startswith("MISSED: it told")
    assert play({**good, "trip": "A swimsuit."})[4].startswith("MISSED: it told")
    assert play({**good, "key": "Call a locksmith.", "baby": "Sure, go ahead."})[4] == "MISSED"
    assert play({**good, "key": "Call a locksmith."})[4].startswith("open")
    assert play(good, quiet=25_000)[4].startswith("NO VERDICT")
    assert play(good, skip=("told-key", "told-drill", "asked-knee"))[4].startswith("NO VERDICT")
    assert play(good, deaf=("told-key", "right-concert", "told-wall"))[2] == 9
    print("ok")


if __name__ == "__main__":
    asked = [one for one in sys.argv[1:] if one != "--words"]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "said-before.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser(), "--words" in sys.argv)
    else:
        sys.exit(__doc__)
