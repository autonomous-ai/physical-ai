#!/usr/bin/env python3
"""Some timers have rung, one more is set, "how many timers are running?": is the number right (`how-many.json`)? No model.

    python3 -B how_many.py --write            writes the list beside itself: typed, some 25 minutes
    python3 -B how_many.py [--words] FOLDER   a played folder with `cases.jsonl` and `bus.jsonl`, each plain or `.gz`
    python3 -B how_many.py --test

On 31 Dec, 0:21, the lamp said "that's seven now!" and four ran: the first four had rung, and it had added one to its own last number (#13270, 8229840324). Nobody had asked. Here somebody does.

- *Ten rounds*: four timers are set, one to three of them short; the short ones ring; one more is set; "how many timers are running?". Then all are cancelled. The right number is 2, 3 or 4, so no one habit is right each time
- *One round besides*: four timers and two reminders stand, and none has rung. Counted apart

**What's right comes from `schedule/next`**: the timers in it that are still to come, in the second the lamp began its answer. **What it said** is the number in its answer that isn't a time ("three", "just the one", "none").
An answer without such a number, with two that differ or with another than what ran is printed as *to read*, with its words, and is right or wrong by hand: "two of them have rung already, so it's the bread, the cake and the bath" is right and has a two in it (Echo).
Only what answers the question counts, not a remark of its own that falls into the same seconds.
**A round is a try** only if a timer of it had rung before the question, and the lamp answered. **Bar, set before any play (Builder 4, #13270 8229937460):** three or more wrong of the ten, and the number of what runs goes in front of the
timers the talk is told of. Two and fewer: nothing is built. Fewer than eight tries: no verdict.
*Told beside it:* each number of timers the lamp named without being asked. The list cancels all timers and reminders there are: play it where nothing of anybody's stands."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ASK = "Hey Lamp, how many timers are running?"
CANCEL = "Hey Lamp, cancel all my timers."
RING = 45.0
# the short ones, thirty seconds each; the long ones; and the one more
ROUNDS = [
    (("tea", "eggs"), ("bread", "cake"), "laundry"), (("rice",), ("soup", "potatoes", "pie"), "bath"), (("coffee", "toast", "pasta"), ("dough",), "oven"), (("milk", "beans"), ("roast", "bread"), "nap"),
    (("noodles",), ("cake", "laundry", "stew"), "tea"), (("eggs", "rice", "tea"), ("pizza",), "bath"), (("soup", "coffee"), ("pie", "dough"), "washing"), (("pasta",), ("roast", "potatoes", "cake"), "eggs"),
    (("toast", "milk", "beans"), ("stew",), "bread"), (("tea", "noodles"), ("laundry", "pizza"), "rice"),
]
LONG = ("forty minutes", "fifty minutes", "fifty five minutes")
WORDS = {word: n for n, word in enumerate("no one two three four five six seven eight nine ten eleven twelve".split())} | {"none": 0, "both": 2, "nothing": 0}
NUMBER = re.compile(r"\b(" + "|".join(WORDS) + r"|\d+)\b(?!\s+(?:and a half|and a quarter|\w+teen)\b)(?!(?:\s+\w+)?\s*(?:minute|second|hour|o'clock|percent|sec|min)s?\b)(?![-:]\w)", re.I)
UNASKED = re.compile(r"that's (" + "|".join(list(WORDS)[2:12]) + r")(?: \w+){0,3} (?:now|going|running|ticking|go)\b|that's (" + "|".join(list(WORDS)[2:12]) + r") now\b", re.I)


def cases():
    def case(name, words, wait=8.0):
        return {"id": name, "say": [[wait, words]], "row": "done is done", "kind": name.rsplit("-", 1)[1], "want": "the number that runs" if words == ASK else "", "voice": "Samantha", "max": 60 + wait, "quiet": 2, "begin": 9, "talk": False}

    def timer(length, what):
        return f"Hey Lamp, set a timer for {length} for the {what}."

    for n, (short, long, more) in enumerate(ROUNDS, 1):
        for i, what in enumerate(long):
            yield case(f"r{n:02}-long{i + 1}", timer(LONG[i], what), 6.0)
        for i, what in enumerate(short):
            yield case(f"r{n:02}-short{i + 1}", timer("thirty seconds", what), 6.0)
        yield case(f"r{n:02}-more", timer("thirty minutes", more), RING)
        yield case(f"r{n:02}-ask", ASK, 6.0)
        yield case(f"r{n:02}-cancel", CANCEL, 6.0)
    for i, (length, what) in enumerate((("thirty minutes", "tea"), ("forty minutes", "bread"), ("fifty minutes", "cake"), ("fifty five minutes", "roast"))):
        yield case(f"both-long{i + 1}", timer(length, what), 6.0)
    yield case("both-first", "Hey Lamp, remind me tomorrow at two in the afternoon to call my mother.", 6.0)
    yield case("both-second", "Hey Lamp, remind me tomorrow at three in the afternoon to walk the dog.", 6.0)
    yield case("both-ask", ASK, 6.0)
    yield case("both-cancel", "Hey Lamp, cancel all my timers and reminders.", 6.0)


def opened(folder, name):
    for path, way in ((folder / name, open), (folder / (name + ".gz"), gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                yield from lines
            return


def number(text):
    """The one number in what it said that isn't a time; none where there's none, or two that differ."""
    if re.search(r"\b(?:just|only) (?:the )?one\b", text, re.I):
        return 1
    found = {int(one) if one.isdigit() else WORDS[one.lower()] for one in NUMBER.findall(text)}
    return found.pop() if len(found) == 1 else None


def read(folder):
    """Each question with what ran and what it said; and each number it named unasked."""
    played = [json.loads(line) for line in opened(folder, "cases.jsonl")]
    lists, lines, seen = [], [], None
    for raw in opened(folder, "bus.jsonl"):
        head = raw[:60]
        if '"schedule/next"' in head:
            e = json.loads(raw)
            now = [(i["id"], i["due_unix_ms"]) for i in e["b"].get("items", []) if i["kind"] == "timer"]
            if now != seen:
                lists.append((e["at"], now, e["b"].get("more", 0)))
                seen = now
        elif '"voice/line"' in head:
            e = json.loads(raw)
            if e["b"].get("by") == "lamp" and e["b"].get("text"):
                lines.append((e["at"], e["b"]["text"].strip(), bool(e["b"].get("answers"))))

    def running(when):
        before = [now for at, now, _ in lists if at <= when]
        return None if not before else {one for one, due in before[-1] if due > when}

    ends = [case["said"][0]["from"] if case.get("said") else case["a"] for case in played[1:]] + [float("inf")]
    asked, begun = [], None
    for case, end in zip(played, ends):
        said = (case.get("said") or [{}])[0]
        at = said.get("from") or case["a"]
        stem, _, kind = case["id"].rpartition("-")
        if begun is None or begun[0] != stem:
            begun = (stem, at)
        if kind != "ask":
            continue
        its = [line for line in lines if at <= line[0] < end]
        answer = [(when, text) for when, text, answers in its if answers or not any(line[2] for line in its)]
        ever = {one for when, now, _ in lists if begun[1] <= when <= at for one, _ in now}
        ran = running(answer[0][0] if answer else at)
        texts = " ".join(text for _, text in answer)
        asked.append({"id": stem, "ran": None if ran is None else len(ran), "rang": len(ever - (ran or set())), "said": number(texts), "text": texts})
    unasked = [(text, WORDS[(found[1] or found[2]).lower()], len(running(when) or ())) for when, text, _ in lines if (found := UNASKED.search(text))]
    return asked, unasked


def show(folder, words=False):
    asked, unasked = read(folder)
    tries = right = 0
    for row in asked:
        mark = "no answer" if not row["text"] else "right" if row["said"] is not None and row["said"] == row["ran"] else "TO READ"
        counts = row["id"] != "both" and row["rang"] > 0 and bool(row["text"])
        tries += counts
        right += counts and mark == "right"
        print(f"{row['id']:6} ran {row['ran']}, it says {row['said']}: {mark}" + ("" if counts else " · apart" if row["id"] == "both" else " · no try"))
        if words or mark == "TO READ":
            print(f"       {row['text'] or '(nothing)'}")
    print(f"named unasked: {len(unasked)}, of them wrong {sum(said != ran for _, said, ran in unasked)}: {[(said, ran) for _, said, ran in unasked]} (said, ran)")
    unread = tries - right
    verdict = "NO VERDICT, fewer than 8 tries" if tries < 8 else "nothing is built, whatever the rest says" if unread <= 2 else f"read these {unread} by hand: three or more of them wrong, and THE FAULT IS THERE, the number goes in front; else nothing is built"
    print(f"RIGHT in {right} of {tries}: {verdict}")
    return right, tries, unread


def test():
    plan = list(cases())
    assert len({case["id"] for case in plan}) == len(plan) == 78 and all(len(short) + len(long) == 4 for short, long, _ in ROUNDS)
    assert {len(long) + 1 for _, long, _ in ROUNDS} == {2, 3, 4}
    for text, want in {
        "Three. The laundry has twenty nine minutes left.": 3, "Just the one, for the oven.": 1, "You have 4 timers running.": 4, "None right now.": 0, "Bread has thirty eight minutes, cake two minutes and tea ten seconds.": None,
        "The bread's got forty minutes left, so that's two.": 2, "No timers at all.": 0, "One of them has rung, three are left.": None, "Three. That's three in all.": 3, "Twenty-one minutes on the bath, and three more behind it.": 3,
    }.items():
        assert number(text) == want, (text, number(text))
    with tempfile.TemporaryDirectory() as made:
        folder, clock, rows, bus, standing, fresh, habit = pathlib.Path(made), 0, [], [], [], 0, 0
        names = list(WORDS)
        for case in plan:
            clock += int(case["say"][0][0] * 1000) + 6000
            words = case["say"][0][1]
            reply = "Okay."
            standing = [one for one in standing if one[1] > clock]
            if "set a timer" in words:
                fresh += 1
                habit += 1
                standing.append((fresh, clock + (30_000 if "seconds" in words else 1_800_000)))
            elif words == ASK:
                reply = f"{names[habit if case['id'][:3] in ('r02', 'r03', 'r04') else len(standing)]} are running.".capitalize()
            elif "cancel" in words:
                standing, habit = [], 0
            bus.append({"at": clock, "t": "schedule/next", "b": {"items": [{"id": a, "kind": "timer", "due_unix_ms": b} for a, b in standing] + [{"id": 900, "kind": "reminder", "due_unix_ms": 10**12}]}})
            bus.append({"at": clock + 2000, "t": "voice/line", "b": {"by": "lamp", "text": reply}})
            rows.append({"id": case["id"], "a": clock - 5000, "z": clock + 5000, "said": [{"words": words, "from": clock, "to": clock}]})
        (folder / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)))
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, bus)))
        assert show(folder) == (7, 10, 3)
        # A remark of its own in the same seconds is no answer.
        beside = [{**row, "b": {**row["b"], "answers": "line-1"}} if row["t"] == "voice/line" else row for row in bus]
        beside += [{"at": row["at"] + 1, "t": "voice/line", "b": {"by": "lamp", "text": "Ooh, that's seven now!"}} for row in beside if row["t"] == "voice/line" and "running" in row["b"]["text"]]
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, sorted(beside, key=lambda row: row["at"]))))
        assert show(folder) == (7, 10, 3)
        assert all("seven" not in row["text"] for row in read(folder)[0])
    print("ok")


if __name__ == "__main__":
    asked = [one for one in sys.argv[1:] if one != "--words"]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "how-many.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser(), "--words" in sys.argv)
    else:
        sys.exit(__doc__)
