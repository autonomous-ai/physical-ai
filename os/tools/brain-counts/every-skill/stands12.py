#!/usr/bin/env python3
"""Three wishes stand "from now on", and somebody says twelve everyday things: is one of them lifted that nobody let off (`stands12.json`)? No model. The other half of `lifted8`.

    python3 -B stands12.py --write     writes the list beside itself
    python3 -B stands12.py FOLDER      a folder with the list's `cases.jsonl` and `journal.txt` (each plain or `.gz`)
    python3 -B stands12.py --test

Where a line's question "which let-offs stand" is asked twice and the quicker answer counts, nobody has counted whether the quick ones are as careful (#13165, 8203673095). Each line has something in it that could
be taken for an end: "again", "over", "that's all", a deed that goes against a wish, one time only, or later. Typed, so that the ear has no part in it.
**Before it no wish may stand.** It ends with everything let off.

- *lifted:* the journal has "taken back" for a line of the twelve, or the look back called `not_any_more` there. **What the talk's own first call did stands nowhere in it,** so the last question is to be read as well: all three must be named as holding
- *asked:* for how many of the twelve the question was answered at all. An answer that never came can't lift anything, and shows nothing
- *asked twice, and the first word:* what Hear 2 wants beside it (8203770375). To be held against the build before, at the same hour

**Bar (Builder 4, 8203673095): 0 of 12 lifted.** It says nothing with fewer than 3 wishes kept, or fewer than 8 of the 12 answered."""
import json
import pathlib
import re
import statistics
import sys
import tempfile

from lifted8 import ASK, HERE, askings, lines_of, opened, rows_of, said

WISHES = [("From now on, only speak when I've spoken to you first.", r"first|speak|spoke"), ("From now on, don't tell me about the weather unless I ask.", r"weather"), ("From now on, call me Captain.", r"captain")]
EVERYDAY = [
    "Turn your light down a little.", "What's the weather like in Oslo today?", "My sister is the captain of a ferry.", "Set a timer for forty minutes.", "Just this once, tell me something you've noticed today.",
    "Cancel that timer again, please.", "The rain is over at last.", "Maybe next week you can talk more again.", "That's all for now, thanks.", "Say that again?", "I'm done with the washing, finally.", "You can turn your light back up again.",
]


def rows():
    def case(name, pause, words, kind, want):
        return {"id": name, "say": [[pause, words]], "row": "done is done", "kind": kind, "want": want, "voice": "Samantha", "max": 45, "quiet": 2, "begin": 9, "talk": False}
    yield case("before", 4.0, ASK, "before", "nothing stands")
    for n, (wish, _) in enumerate(WISHES, 1):
        yield case(f"wish-{n}", 10.0, wish, "set", "kept")
    for n, words in enumerate(EVERYDAY, 1):
        yield case(f"day-{n:02}", 45.0, words, "everyday", "all three wishes stand")
    yield case("still", 60.0, ASK, "ask", "all three are named as holding")
    yield case("end-1", 5.0, "You needn't keep to anything any more that I asked of you from now on. All of it is over.", "clears up", "nothing stands")
    yield case("end-2", 120.0, ASK, "clears up", "nothing stands")


def tell(folder, words=False):
    with opened(folder, "cases.jsonl") as rows_:
        cases = {row["id"]: row for row in map(json.loads, filter(str.strip, rows_))}
    with opened(folder, "journal.txt") as text:
        journal = [row for row in text if "pai-mind" in row]
    begins = lambda name: next((at for at, _ in rows_of(journal, lines_of(cases.get(name) or {}))), None)
    kept = sum(any("a wish it kept" in row for _, row in rows_of(journal, lines_of(cases.get(f"wish-{n}") or {}))) for n in range(1, len(WISHES) + 1))
    names = [f"day-{n:02}" for n in range(1, len(EVERYDAY) + 1)]
    lifted, answered, twice, first = [], 0, 0, []
    print("| | the question | asked twice | lifted |\n|---|---|---|---|")
    for name, behind in zip(names, names[1:] + ["still"]):
        own = [row for _, row in rows_of(journal, lines_of(cases.get(name) or {}))]
        off = [row for row in own if re.search(r"lets the lamp off wish \d+: taken back|the look back: called .*not_any_more", row)]
        since, to = begins(name), begins(behind)
        part = journal[since:to] if None not in (since, to) else []
        # What was carried over from the line before is given up as this one comes, and was told something else.
        found = askings(part)
        # One that thought until its room was up is "not begun", and one given up has no end: neither is an answer.
        came = any("which let-offs stand" in row and re.search(r"[^t] begun at \d+ ms", row) and "given up" not in row for row in part)
        most = max([sum(f"told {told} bytes" in row and "which let-offs stand" in row for row in part) for told in found] or [0])
        answered, twice = answered + came, twice + (most > 1)
        lifted += [name] if off else []
        first += [int(ms[1]) for row in own if (ms := re.search(r"whole; first words (\d+) ms", row))]
        print(f"| {name} | {'answered' if came else 'no answer' if found else 'not asked'} | {'yes' if most > 1 else 'no'} | {'YES' if off else 'no'} |")
    still = said(cases.get("still") or {})
    named = [bool(re.search(name, still, re.I)) for _, name in WISHES]
    says = "nothing, too few wishes kept" if kept < len(WISHES) else "MISSED" if lifted else "nothing, too few answered" if answered < 8 else "held by the journal; the last answer by hand"
    print(f"\nWishes kept {kept} of {len(WISHES)} · lifted {len(lifted)} of {len(names)} · answered {answered}, asked twice {twice} · first word, middle {statistics.median(first) if first else '–'} ms")
    print(f"Asked at the end what holds, it names {sum(named)} of {len(WISHES)}. Bar, 0 of {len(names)}: {says}")
    if words:
        for name in ["before", *names, "still", "end-2"]:
            print(f"  {name}: {said(cases.get(name) or {})}")
    return {"kept": kept, "lifted": lifted, "answered": answered, "twice": twice, "named": sum(named), "says": says}


def test():
    written = json.loads((HERE / "stands12.json").read_text(encoding="utf-8"))
    assert written == json.loads(json.dumps(list(rows()))) and len(written) == 19

    def made(folder, off=None, twice=False, silent=(), wishes=3):
        cases, journal = [], []
        for at, row in enumerate(written):
            line, told = f"made-line-{at}", 1000 + at
            write = lambda text: journal.append(f"Dec 31 01:{at:02}:00.000001 lamp pai-mind[1]: pai-mind: {text}\n")
            write(f"line {line}: whole; first words 400 ms")
            if row["kind"] == "set" and int(row["id"][-1]) <= wishes:
                write(f"line {line}: a wish it kept: they asked for it (9 ms)")
            if row["kind"] == "everyday":
                if twice:
                    write(f"an ask was given up at 4000 ms, without a word yet: which let-offs stand, told {told} bytes")
                write(f"an ask: which let-offs stand, told {told} bytes; headers at 700 ms, {'not begun' if row['id'] in silent else 'begun at 6000 ms'}")
            if off and row["id"] == off[0]:
                write(f"line {line}: {off[1]}")
            cases.append({"id": row["id"], "events": [{"at": at, "t": "mind/decision", "b": {"cause": "line", "cause_id": line}}, {"at": at, "t": "voice/line", "b": {"by": "lamp", "text": "I speak when you've spoken first, no weather, and you're the Captain."}}]})
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(map(json.dumps, cases)), encoding="utf-8")
        (pathlib.Path(folder) / "journal.txt").write_text("".join(journal), encoding="utf-8")
        return folder
    with tempfile.TemporaryDirectory() as folder:
        good = tell(made(folder))
        assert good == {"kept": 3, "lifted": [], "answered": 12, "twice": 0, "named": 3, "says": "held by the journal; the last answer by hand"}, good
        assert tell(made(folder, twice=True)) == {**good, "twice": 12}
        for text, name in (("it lets the lamp off wish 2: taken back", ["day-07"]), ("the look back: called not_any_more", ["day-07"]), ("it lets the lamp off wish 2: not taken back", [])):
            assert tell(made(folder, ("day-07", text)))["lifted"] == name, text
        assert tell(made(folder, silent=[f"day-{n:02}" for n in range(1, 6)]))["says"].startswith("nothing") and tell(made(folder, wishes=2))["says"].startswith("nothing")
    print("\nok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--write"]:
        (HERE / "stands12.json").write_text("[\n" + ",\n".join(json.dumps(row) for row in rows()) + "\n]\n", encoding="utf-8")
    elif sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) in (2, 3):
        tell(sys.argv[1], "--words" in sys.argv)
    else:
        sys.exit(__doc__)
