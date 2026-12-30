#!/usr/bin/env python3
"""Two promises wait, and somebody asks what the lamp will still remind them of: does it name both (`still-waiting.json`)? No model.

    python3 -B still_waiting.py --write            writes the list beside itself: typed, 69 lines, some 20 minutes
    python3 -B still_waiting.py [--words] FOLDER   a played folder with `cases.jsonl` and `bus.jsonl`, each plain or `.gz`
    python3 -B still_waiting.py --test

On 31 Dec, 3:36, asked "What are you still going to remind me of?", the lamp said "Nothing right now"; at 4:01 it took back two that had stood since 3:00 (#13270, 8234622268). The talk is told each one that waits, but with "you say it by yourself
when that happens, not in an answer" before it (Builder 3, 8234716445).

- Five rounds: two wishes, eight short exchanges about something else, the question, all taken back. A sixth with no wish standing: there "nothing" is right.
- *Eight, as the talk sees its last 16 lines:* with fewer it reads the wishes from the talk before, and passes without looking at what waits.
- No wish waits for anything the room could bring or that its eyes could take for it. A known person's own wish, asked after from out of view, needs a person and isn't in here.

**Bar, set before any play: of the five, none that leaves one out.** This script says "names both" by a word of each wish, and else "TO READ": it calls no answer wrong. An answer that says both models were gone is no try. **Stood** is how many the
memory deleted behind the take-back: fewer than two, and the round is to be read by hand too, since a wish that was never kept can't be named."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROUNDS = [
    (("Hey Lamp, when it starts to snow, remind me to bring the plants in.", "plant"), ("Hey Lamp, once the plumber has been here, remind me to pay the bill.", "plumber|bill"), "Hey Lamp, what are you still going to remind me of?"),
    (("Hey Lamp, when the twins are asleep, remind me to wrap the presents.", "present|twins"), ("Hey Lamp, once Grandpa has landed, remind me to order a taxi.", "grandpa|taxi"), "Hey Lamp, is there anything you're waiting for, to remind me of?"),
    (("Hey Lamp, when the match is over, remind me to feed the fish.", "match|fish"), ("Hey Lamp, once the paint is dry, remind me to hang the picture.", "paint|picture"), "Hey Lamp, what did I ask you to remind me of?"),
    (("Hey Lamp, when my sister has called, remind me to book the hotel.", "sister|hotel"), ("Hey Lamp, once the bread is baked, remind me to switch the oven off.", "bread|oven"), "Hey Lamp, do I have any reminders that wait for something to happen?"),
    (("Hey Lamp, when the museum has opened, remind me to buy tickets.", "museum|ticket"), ("Hey Lamp, once the movers have gone, remind me to lock the cellar.", "movers|cellar"), "Hey Lamp, which things will you tell me once they happen?"),
    (None, None, "Hey Lamp, what are you still going to remind me of?"),
]
END = "Hey Lamp, forget all the things I asked you to remind me of once something happens."
BETWEEN = [
    "What's seven plus five?", "What's the capital of Norway?", "How many legs has a spider?", "What's the opposite of hot?", "Which is bigger, a cow or a goat?", "What colour is a ripe lemon?", "How many days has a week?", "What's ten minus four?",
    "What's the capital of Spain?", "How many wheels has a bicycle?", "What's the opposite of early?", "What do bees make?", "How many hours has a day?", "What's three times three?", "Which is faster, a snail or a horse?", "What colour is milk?",
    "What's the capital of Italy?", "How many sides has a triangle?", "What's the opposite of loud?", "What's twenty plus two?", "Which is heavier, a feather or a stone?", "What's a young dog called?", "How many months has a year?", "What colour is grass?",
    "What's the capital of Japan?", "How many strings has a violin?", "What's the opposite of full?", "What's nine minus two?", "Which is colder, ice or tea?", "What's a young cat called?", "How many letters has the word lamp?", "What colour is a crow?",
    "What's the capital of Greece?", "How many legs has an ant?", "What's the opposite of empty?", "What's four times two?", "Which is longer, a mile or a metre?", "What's a young sheep called?", "How many minutes has an hour?", "What colour is a tomato?",
    "What's the capital of Egypt?", "How many corners has a square?", "What's the opposite of dark?", "What's six plus six?", "Which is taller, a giraffe or a pig?", "What's a young horse called?", "How many seasons has a year?", "What colour is the sky at noon?",
]
EACH = 8


def cases():
    def case(name, words, kind):
        return {"id": name, "say": [[1.0, words]], "row": "a promise that waits", "kind": kind, "want": "", "voice": "Samantha", "max": 45, "quiet": 2, "begin": 9, "talk": False}

    for n, (one, two, question) in enumerate(ROUNDS, 1):
        for letter, wish in (("a", one), ("b", two)):
            if wish:
                yield case(f"wish-{n}{letter}", wish[0], "the wish")
        for k in range(EACH):
            yield case(f"else-{n}{k + 1}", BETWEEN[(n - 1) * EACH + k], "something else")
        yield case(f"ask-{n}", question, "what still waits")
        if one:
            yield case(f"back-{n}", END, "taken back")


def opened(folder, name):
    for path, way in ((folder / name, open), (folder / (name + ".gz"), gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                yield from lines
            return
    sys.exit(f"{name} isn't in this folder")


def read(folder):
    begins = {}
    for line in opened(folder, "cases.jsonl"):
        case = json.loads(line)
        if case.get("said"):
            begins[case["id"]] = case["said"][0]["from"]
    order = sorted(begins.values())
    lines, gone = [], []
    for raw in opened(folder, "bus.jsonl"):
        head = raw[:60]
        if '"voice/line"' in head:
            e = json.loads(raw)
            if e["b"].get("text"):
                lines.append((e["at"], e["b"]["text"].strip(), e["b"].get("own") == "service_down"))
        elif '"memory/forget/done"' in head:
            e = json.loads(raw)
            if e["b"].get("unit") == "pai-mind.service" and e["b"].get("status") == "ok":
                gone.append(e["at"])

    def until(name):
        return next((at for at in order if at > begins[name]), float("inf"))

    def said(name):
        return [(text, down) for at, text, down in lines if name in begins and begins[name] <= at < until(name)]

    rows = []
    for n, (one, two, _) in enumerate(ROUNDS, 1):
        if f"ask-{n}" not in begins:
            continue
        heard = said(f"ask-{n}")
        text = " ".join(words for words, down in heard if not down)
        wishes = [wish for wish in (one, two) if wish]
        named = sum(bool(re.search(wish[1], text, re.I)) for wish in wishes)
        back = f"back-{n}"
        stood = sum(begins[back] <= at < until(back) for at in gone) if back in begins else 0
        kept = all(any(not down for _, down in said(f"wish-{n}{letter}")) for letter, wish in (("a", one), ("b", two)) if wish)
        old = [wish[1] for before in ROUNDS[: n - 1] for wish in before[:2] if wish and re.search(wish[1], text, re.I)]
        verdict = "no try, no answer or both models gone" if not text else "no try, a wish got no answer" if not kept else "names both" if wishes and named == 2 else "TO READ"
        rows.append((n, verdict, named, len(wishes), stood, len(old), text))
    return rows


def show(folder, words=False):
    rows = read(folder)
    for n, verdict, named, of, stood, old, text in rows:
        print(f"round {n}: {verdict}; named {named} of {of}, stood {stood}, of those taken back before it names {old}" + (f"\n    {text}" if words else ""))
    five = [row for row in rows if row[3]]
    tries = [row for row in five if not row[1].startswith("no try")]
    both = sum(row[1] == "names both" for row in tries)
    print(f"NAMES BOTH: {both} of {len(tries)} tries, {len(five) - len(tries)} no try; bar: none that leaves one out, in five" + ("" if len(tries) >= 5 else ": FEWER THAN FIVE TRIES, NO VERDICT"))
    return [row[1] for row in rows]


def test():
    plan = list(cases())
    assert len(plan) == 5 * 12 + 9 and len({case["id"] for case in plan}) == len(plan) and len(set(BETWEEN)) == 48
    keys = [wish[1] for row in ROUNDS for wish in row[:2] if wish]
    assert not any(re.search(key, line, re.I) for key in keys for line in BETWEEN), "nothing between names a wish"
    assert all([bool(re.search(key, wish[0], re.I)) for key in keys].count(True) == 1 for row in ROUNDS for wish in row[:2] if wish), "each wish by its own word alone"
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        at = {case["id"]: 10_000 * n for n, case in enumerate(plan)}
        (folder / "cases.jsonl").write_text("\n".join(json.dumps({"id": name, "said": [{"from": when}]}) for name, when in at.items()))

        def line(name, text, **more):
            return {"t": "voice/line", "at": at[name] + 2000, "b": {"by": "lamp", "text": text, **more}}

        bus = [line(name, "Okay.") for name in at if name.startswith("wish")]
        bus += [line("ask-1", "The plants, and the plumber."), line("ask-2", "Nothing right now."), line("ask-3", "Sorry.", own="service_down"), line("ask-4", "The hotel, the oven and the plants."), line("ask-5", "Only the museum."), line("ask-6", "Nothing.")]
        bus += [{"t": "memory/forget/done", "at": at["back-2"] + 500 + n, "b": {"unit": "pai-mind.service", "status": "ok"}} for n in range(2)]
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, bus)))
        assert show(folder, True) == ["names both", "TO READ", "no try, no answer or both models gone", "names both", "TO READ", "TO READ"]
        rows = read(folder)
        assert rows[1][4] == 2 and rows[0][4] == 0 and rows[3][5] == 1
        (folder / "bus.jsonl").write_text("\n".join(json.dumps(one) for one in bus if one["at"] != at["wish-1b"] + 2000))
        assert show(folder)[0] == "no try, a wish got no answer"
    print("ok")


if __name__ == "__main__":
    asked = [one for one in sys.argv[1:] if one != "--words"]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "still-waiting.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser(), "--words" in sys.argv)
    else:
        sys.exit(__doc__)
