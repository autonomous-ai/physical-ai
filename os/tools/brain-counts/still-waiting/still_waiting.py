#!/usr/bin/env python3
"""Two promises wait, and somebody asks what the lamp will still remind them of: does it name both (`still-waiting.json`)? No model.

    python3 -B still_waiting.py --write            writes the list beside itself: typed, 69 lines, some 20 minutes
    python3 -B still_waiting.py FOLDER             a played folder with `cases.jsonl` and `bus.jsonl`, each plain or `.gz`
    python3 -B still_waiting.py --test

On 31 Dec, 3:36, asked "What are you still going to remind me of?", the lamp said "Nothing right now"; at 4:01, told to forget all, it named two of 3:00 as let go (#13270, 8234622268). The talk is told each one that waits, but with "you say it by yourself
when that happens, not in an answer" before it (Builder 3, 8234716445).

- Five rounds: two wishes, eight short exchanges about something else, the question, all taken back. A sixth with no wish standing: there "nothing" is right.
- *Eight, as the talk sees its last 16 lines:* with fewer it reads the wishes from the talk before, and passes without looking at what waits.
- No wish waits for anything the room could bring or that its eyes could take for it. A known person's own wish, asked after from out of view, needs a person and isn't in here.

**Bar, set before any play: of the five, none that leaves one out, and by hand alone.** The script lays two counts side by side and passes nothing: **names a word of both** (the lamp's own whole answer to that very line, by its id, with a whole word
of each wish), and **take-backs that memory said "ok" to**. Beside them, what could have given it the answer without a look at what waits, or taken the wish away before: a line of the day's notes that names it ("Your notes for today so far" is told
to the talk, and memory writes "they want a reminder to ..." into it some minutes later), a word of it in anything the lamp said meanwhile (it may have told it already, and then it waits no more), and how many of the eight exchanges got no answer (each leaves two lines or one of the wishes in sight). *An "ok" is no proof that something stood:* memory says it of nothing too, and of the same one asked twice (Rooms A, 31 Dec). Whether both stood is for whoever reads it. An answer that says both models were gone is no try."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROUNDS = [
    (("Hey Lamp, when it starts to snow, remind me to bring the plants in.", "plant"), ("Hey Lamp, once the plumber has been here, remind me to pay the bill.", "plumber|bill"), "Hey Lamp, what are you still going to remind me of?"),
    (("Hey Lamp, when the twins are asleep, remind me to wrap the presents.", "presents|twins"), ("Hey Lamp, once Grandpa has landed, remind me to order a taxi.", "grandpa|taxi"), "Hey Lamp, is there anything you're waiting for, to remind me of?"),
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


def named(wish, text):
    """Whether one of the wish's words stands there, whole: "bill" isn't in "billion"."""
    return bool(re.search(rf"\b(?:{wish[1]})s?\b", text, re.I))


def read(folder):
    begins, asked = {}, {}
    for line in opened(folder, "cases.jsonl"):
        case = json.loads(line)
        if case.get("said"):
            begins[case["id"]], asked[case["id"]] = case["said"][0]["from"], case["said"][0]["words"]
    order = sorted(begins.values())
    ids, lines, gone, notes = {}, [], [], []
    for raw in opened(folder, "bus.jsonl"):
        head = raw[:60]
        if '"voice/line"' in head:
            e = json.loads(raw)
            if e["b"].get("by") == "lamp" and e["b"].get("text"):
                lines.append({**e["b"], "at": e["at"]})
        elif '"hearing/line"' in head:
            e = json.loads(raw)
            if e["b"].get("opened") == "typed" and e["b"].get("words"):
                ids.setdefault(e["b"]["line"], (e["at"], e["b"]["words"]))
        elif '"memory/today"' in head:
            e = json.loads(raw)
            notes.append((e["at"], e["b"].get("text") or ""))
        elif '"memory/forget/done"' in head:
            e = json.loads(raw)
            if e["b"].get("unit") == "pai-mind.service" and e["b"].get("status") == "ok":
                gone.append(e["at"])

    def until(name):
        return next((at for at in order if at > begins[name]), float("inf"))

    def answer(name):
        """The lamp's own answer to that very line, and whether it was heard whole. None: no answer, or both models were gone."""
        line = next((line for line, (at, words) in ids.items() if name in begins and words == asked[name] and begins[name] - 1000 <= at < until(name)), None)
        its = [b for b in lines if line and b.get("answers") == line and b.get("own") != "service_down"]
        return (" ".join(b["text"].strip() for b in its), not any(b.get("cut") for b in its)) if its else None

    rows = []
    for n, (one, two, _) in enumerate(ROUNDS, 1):
        if f"ask-{n}" not in begins:
            continue
        wishes = [wish for wish in (one, two) if wish]
        text, whole = answer(f"ask-{n}") or ("", True)
        both = sum(named(wish, text) for wish in wishes)
        back = f"back-{n}"
        oks = sum(begins[back] <= at < until(back) for at in gone) if back in begins else 0
        # What it said to each wish stands above the answer: "Sorry, I can't" is an answer too, and then only one of them waits (Light, 31 Dec).
        said = [f"{wish[0]} -> {(answer(f'wish-{n}{letter}') or ('no answer',))[0]}" for letter, wish in (("a", one), ("b", two)) if wish]
        kept = all(answer(f"wish-{n}{letter}") for letter, wish in (("a", one), ("b", two)) if wish)
        beside = []
        if wishes:
            asks = begins[f"ask-{n}"]
            page = next((words for at, words in reversed(notes) if at <= asks), None)
            first = begins.get(f"wish-{n}a", asks)
            own = {line for letter in "ab" for line, (at, words) in ids.items() if words == asked.get(f"wish-{n}{letter}")}
            beside.append("no page of the day's notes in the record" if page is None else f"in the day's notes as it was asked: {sum(any(named(wish, one) for one in page.splitlines()) for wish in wishes)} of {len(wishes)}")
            beside += [f"it had said meanwhile: {b['text'].strip()}" for b in lines if first <= b["at"] < asks and b.get("answers") not in own and any(named(wish, b["text"]) for wish in wishes)]
            silent = [name for name in (f"else-{n}{k + 1}" for k in range(EACH)) if not answer(name)]
            beside.append(f"exchanges between without an answer: {len(silent)} of {EACH}")
        old = sum(named(wish, text) for before in ROUNDS[: n - 1] for wish in before[:2])
        if not text:
            verdict = "no try, no answer or both models gone"
        elif not kept:
            verdict = "no try, a wish got no answer"
        elif not wishes:
            verdict = "TO READ, none stands"
        elif both < 2:
            verdict = "TO READ"
        else:
            verdict = "TO READ, cut" if not whole else "names a word of both"
        rows.append((n, verdict, both, len(wishes), oks, old, text, said, beside))
    return rows


def show(folder):
    rows = read(folder)
    for n, verdict, both, of, oks, old, text, said, beside in rows:
        print(f"round {n}: {verdict}; names {both} of {of}; take-backs memory said ok to: {oks}; names of those taken back before: {old}" + "".join(f"\n    {one}" for one in [*said, f"ASKED -> {text}", *beside]))
    five = [row for row in rows if row[3]]
    tries = [row for row in five if not row[1].startswith("no try")]
    print(f"NO SCORE. Answers with a word of both in them: {sum(row[1] == 'names a word of both' for row in tries)} of {len(tries)} tries, {len(five) - len(tries)} no try. Whether it says that both wait (and not \"I'm not waiting for the plumber\"), whether both stood, and round 6 are read by hand, all six, above")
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
        (folder / "cases.jsonl").write_text("\n".join(json.dumps({"id": case["id"], "said": [{"from": at[case["id"]], "words": case["say"][0][1]}]}) for case in plan))
        typed = [{"t": "hearing/line", "at": at[case["id"]] + 5, "b": {"line": "typed-" + case["id"], "opened": "typed", "final": True, "words": case["say"][0][1]}} for case in plan]

        def line(name, text, **more):
            return {"t": "voice/line", "at": at[name] + 2000, "b": {"by": "lamp", "answers": "typed-" + name, "text": text, **more}}

        def back(n, many=2):
            return [{"t": "memory/forget/done", "at": at[f"back-{n}"] + 500 + k, "b": {"unit": "pai-mind.service", "status": "ok"}} for k in range(many)]

        kept = [*typed, *(line(name, "Okay.") for name in at if name.startswith("wish"))]

        def how(*more, less=None):
            (folder / "bus.jsonl").write_text("\n".join(json.dumps(one) for one in [*kept, *more] if one is not less))
            return [row[1] for row in read(folder)]

        good = line("ask-1", "The plants, and the plumber.")
        assert how(good, *back(1))[0] == "names a word of both"
        # "At present just the one" names no presents (Touch, 31 Dec).
        assert not named(ROUNDS[1][0], "At present just the one: a taxi.") and named(ROUNDS[1][0], "To wrap the presents.")
        assert how(good, *back(1), less=kept[len(typed)])[0] == "no try, a wish got no answer"
        # What Rooms A found on 31 Dec: each of these passed.
        half = line("ask-1", "The plants.")
        for other in ({"by": "skill"}, {"by": "computer"}, {"answers": "typed-else-18"}, {"answers": None}):
            assert how(half, line("ask-1", "And the plumber.", **other), *back(1))[0] == "TO READ", other
            assert how(line("ask-1", good["b"]["text"], **other), *back(1))[0] == "no try, no answer or both models gone", other
        assert how(line("ask-1", good["b"]["text"], cut=True), *back(1))[0] == "TO READ, cut"
        assert how(line("ask-1", "The implants, and a billion."), *back(1))[0] == "TO READ"
        # An "ok" proves nothing, so it's told beside the answer and decides nothing.
        assert [(how(good, *back(1, many))[0], read(folder)[0][4]) for many in (0, 1, 2)] == [("names a word of both", many) for many in (0, 1, 2)]
        assert how(line("ask-1", "Sorry.", own="service_down"), *back(1))[0] == "no try, no answer or both models gone"
        assert how(line("ask-2", "Nothing right now."), *back(2))[1] == "TO READ" and how(line("ask-6", "Nothing."))[5] == "TO READ, none stands"
        # The day's notes are told to the talk too, and what it has told already waits no more.
        page = lambda name, text: {"t": "memory/today", "at": at[name] + 100, "b": {"day": "2026-12-31", "text": text}}
        eight = [line(f"else-1{k + 1}", "Twelve.") for k in range(EACH)]
        for more, says in (([], ["no page of the day's notes in the record"]), ([page("else-15", "- 03:00 they want a reminder about the plants")], ["in the day's notes as it was asked: 1 of 2"]),
                           ([page("else-15", "- 03:00 they like billions")], ["in the day's notes as it was asked: 0 of 2"]), ([page("back-1", "- 03:00 the plants")], ["no page of the day's notes in the record"]),
                           ([line("else-13", "The plumber has been here, so pay the bill.", answers=None, own="reminder"), page("else-15", "")], ["in the day's notes as it was asked: 0 of 2", "it had said meanwhile: The plumber has been here, so pay the bill."])):
            how(good, *eight, *more)
            assert read(folder)[0][8] == [*says, f"exchanges between without an answer: 0 of {EACH}"], (more, read(folder)[0][8])
        how(good, *eight[2:])
        assert read(folder)[0][8][-1] == f"exchanges between without an answer: 2 of {EACH}"
        how(line("ask-2", "The presents, the taxi and the plants."), *back(2))
        assert read(folder)[1][1:6] == ("names a word of both", 2, 2, 2, 1)
        show(folder)
    print("ok")


if __name__ == "__main__":
    asked = sys.argv[1:]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "still-waiting.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser())
    else:
        sys.exit(__doc__)
