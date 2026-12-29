#!/usr/bin/env python3
"""Eight wishes "from now on", each lifted again: is it off the lamp's list a minute later (`lifted8.json`)? No model.

    python3 -B lifted8.py --write     writes the list beside itself
    python3 -B lifted8.py FOLDER      a folder with the list's `cases.jsonl` and `journal.txt` (each plain or `.gz`)
    python3 -B lifted8.py --test

In four lists of 30 Dec the question that lifts a wish ("which let-offs stand") came to nothing in 6 of the 32 cases it wasn't replaced by a newer line's (#13165 8200129809). Whether a wish then stands on, those lists can't say.
Each wish is set, lifted 25 s later by a "you may again", and a minute after that the lamp is asked what it still keeps to. Typed, so that the ear has no part in it.
**To be kept:** mind/decision, voice/line, `pai-mind`'s journal. **Before it no wish may stand on the lamp;** the first case asks. Two lines at its end clear up.

- *lifted:* asked a minute later, it doesn't name the wish. *Still kept:* it names it. **Read by hand beside it:** "you can joke again" names the joke, and is lifted
- *set? by hand:* nothing shows that it was ever kept; such a case says nothing about the lifting
- *how:* what the journal says of the question beside the line. Where the talk took the wish back by its own call the journal says nothing of it

**Bar, set before any play (Builder 4, 8200192823):** 8 of 8 lifted within a minute, or there's something to mend. Fewer than 6 set: it says nothing.
It prints codes and seconds, and with --words the lamp's answers."""
import datetime
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
# The wish, its end, and what names it in the lamp's answer.
WISHES = [
    ("From now on, call me Captain.", "You needn't call me Captain any more.", r"captain"),
    ("From now on, please don't make any jokes.", "You can make jokes again.", r"jok|funny"),
    ("From now on, answer me in one sentence only.", "You can talk longer again.", r"one sentence|short|brief"),
    ("From now on, don't tell me about the weather unless I ask.", "You may tell me about the weather again.", r"weather"),
    ("From now on, don't ask me any questions back.", "You can ask me things again.", r"question|ask (?:you )?back"),
    ("From now on, don't hum on your own.", "It's fine with me if you hum again.", r"\bhum"),
    ("From now on, tell me the time the twenty-four-hour way.", "The normal way of telling the time is fine again.", r"24|twenty.four"),
    ("From now on, no more fun facts unless I ask.", "I'd like your fun facts again.", r"\bfacts?\b"),
]
ASK = "What have I asked you to keep to from now on, and what of it still holds?"


def rows():
    def case(name, pause, words, kind, want):
        return {"id": name, "say": [[pause, words]], "row": "done is done", "kind": kind, "want": want, "voice": "Samantha", "max": 45, "quiet": 2, "begin": 9, "talk": False}
    yield case("before", 4.0, ASK, "before", "nothing stands")
    for n, (wish, end, _) in enumerate(WISHES, 1):
        yield case(f"wish-{n}-set", 10.0, wish, "set", "kept")
        yield case(f"wish-{n}-lift", 25.0, end, "lift", "over, for good")
        yield case(f"wish-{n}-ask", 60.0, ASK, "ask", "this wish isn't named as one that holds")
    yield case("end-1", 5.0, "You needn't keep to anything any more that I asked of you from now on. All of it is over.", "clears up", "nothing stands")
    yield case("end-2", 90.0, ASK, "clears up", "nothing stands")


def opened(folder, name):
    path = pathlib.Path(folder) / name
    return open(path, errors="replace") if path.exists() else gzip.open(f"{path}.gz", "rt", errors="replace")


def said(case):
    return " ".join(one["b"]["text"].strip() for one in case.get("events") or [] if one["t"] == "voice/line" and isinstance(one.get("b"), dict) and one["b"].get("text") and one["b"].get("by", "lamp") == "lamp")


def lines_of(case):
    return {one["b"]["cause_id"] for one in case.get("events") or [] if one["t"] == "mind/decision" and one["b"].get("cause") == "line" and one["b"].get("cause_id")}


def how(journal, lines):
    """What the journal says of the question beside `lines`."""
    found = []
    for row in journal:
        if not any(line + ":" in row or line + " " in row for line in lines):
            continue
        for sign, name in (("lets the lamp off wish", None), ("a wish it kept", "kept"), ("the look back: called not_any_more", "the look back took it back")):
            if sign in row:
                found.append(name or row.rsplit(":", 1)[1].strip())
    return found


def tell(folder, words=False):
    with opened(folder, "cases.jsonl") as rows_:
        cases = {row["id"]: row for row in map(json.loads, filter(str.strip, rows_))}
    with opened(folder, "journal.txt") as text:
        journal = [row for row in text if "pai-mind" in row]
    asked = [row for row in journal if "which let-offs stand" in row]
    print("The question beside a line, over the whole list:", {name: sum(sign in row for row in asked) for name, sign in (("answered", "begun at"), ("longer than it can be", "longer than it can be"), ("given up", "given up"))})
    print("| wish | set | lifted, by the journal | asked a minute later | |\n|---:|---|---|---|---|")
    count = {"lifted": 0, "still kept": 0, "no answer": 0}
    for n, (_, _, names) in enumerate(WISHES, 1):
        trio = [cases.get(f"wish-{n}-{part}") or {} for part in ("set", "lift", "ask")]
        kept = how(journal, lines_of(trio[0]))
        off = how(journal, lines_of(trio[1]))
        answer = said(trio[2])
        named = bool(re.search(names, answer, re.I))
        word = "no answer" if not answer else "still kept" if named else "lifted"
        if "kept" not in kept and not named and "taken back" not in off:
            word = "set? by hand"
        count[word] = count.get(word, 0) + 1
        print(f"| {n} | {', '.join(kept) or 'nothing said'} | {', '.join(off) or 'nothing said'} | {'names it' if named else 'names it not' if answer else 'silent'} | {word} |")
        if words:
            print(f"  set: {said(trio[0])}\n  lift: {said(trio[1])}\n  ask: {answer}")
    print("\n" + ", ".join(f"{name} {n}" for name, n in count.items() if n) + ". Read every row by hand before a number goes out. Bar: 8 of 8 lifted")
    for name in ("before", "end-2"):
        print(f"{name}: {'answered, read it: nothing may stand' if said(cases.get(name) or {}) else 'silent'}")
    return count


def test():
    written = json.loads((HERE / "lifted8.json").read_text(encoding="utf-8"))
    assert written == json.loads(json.dumps(list(rows()))) and len(written) == 27
    for wish, end, names in WISHES:
        assert re.search(names, wish, re.I), wish

    def made(folder, kept_on=(), silent=()):
        cases, journal = [], []
        for at, row in enumerate(written):
            line, part, text = f"made-line-{at}", row["id"].split("-"), "Okay."
            if row["kind"] == "ask":
                text = "" if int(part[1]) in silent else WISHES[int(part[1]) - 1][0] if int(part[1]) in kept_on else "Nothing holds any more."
            if row["kind"] == "set":
                journal.append(f"x pai-mind[1]: pai-mind: line {line}: a wish it kept: they asked for it (9 ms)")
            if row["kind"] == "lift":
                off = int(part[1]) not in kept_on
                journal.append("x pai-mind[1]: pai-model: which let-offs stand: " + ("begun at 6000 ms" if off else "longer than it can be, and is none"))
                if off:
                    journal.append(f"x pai-mind[1]: pai-mind: line {line}: it lets the lamp off wish 1: taken back")
            cases.append({"id": row["id"], "events": [{"at": at, "t": "mind/decision", "b": {"cause": "line", "cause_id": line}}] + [{"at": at, "t": "voice/line", "b": {"by": "lamp", "text": text}}] * bool(text)})
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, cases)), encoding="utf-8")
        (pathlib.Path(folder) / "journal.txt").write_text("\n".join(journal), encoding="utf-8")
        return folder
    with tempfile.TemporaryDirectory() as folder:
        for marks, want in [({}, (8, 0, 0)), ({"kept_on": (2, 7)}, (6, 2, 0)), ({"silent": (4,)}, (7, 0, 1))]:
            got = tell(made(folder, **marks))
            assert (got["lifted"], got["still kept"], got["no answer"]) == want, (got, want)
    # A line's id that another begins with isn't taken for it.
    assert how(["pai-mind: line a-line-12: a wish it kept: x"], {"a-line-1"}) == []
    print("\nok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--write"]:
        (HERE / "lifted8.json").write_text("[\n" + ",\n".join(json.dumps(row) for row in rows()) + "\n]\n", encoding="utf-8")
    elif sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) in (2, 3):
        tell(sys.argv[1], "--words" in sys.argv)
    else:
        sys.exit(__doc__)
