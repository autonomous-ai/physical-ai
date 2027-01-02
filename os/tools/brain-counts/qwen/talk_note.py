#!/usr/bin/env python3
"""An hour later the lamp can't say what people talked about: their words are out of the talk's reach after some four minutes, and nothing that says what it was about takes their place (#13470, 2 January: 8294031236, 8294035233). Once their
talk is over, can one short question say what it was about? Nothing of it is built, and nothing is written into any memory here.
The first try asked the thought that begins then for a note (print 4757, 7:17): MISSED, 12 and 6 of 23, where today keeps none, and it did 8 and 11 other things for 3. The right moment and the wrong place (the PM, 8294486595), so now it is a question of its own, as a look is one.
The second try asked that over the same 23 talks (print 4758, 7:30): MISSED, 6 and 6 of 23. Of the meeting film's three talks it told all three, both times; the other twenty were scraps heard across a room, fifty words in the middle. So the third
is over talk that can be heard, pieces of a free corpus (AMI, CC BY 4.0) through the lamp's own ear (the PM, 8294723189), and it asks in two ways: once at a piece's end, and for each stretch as its lines are about to fall out of the lamp's list.
It said what the talk was about 43 times of 43 (print 4760), and two blind readers found the subject right in 85 of 86 notes and something told too surely in 20: a suggestion as settled, a detail with the wrong thing, how many they were (print 4761). So the fourth
asks for each thing as surely as it was said (`asked`), and then, with that sentence and the lines once more, puts right what isn't so (`checked`).

    URL=... KEY=... python3 -B talk_note.py RECORD [RECORD ...] --part "2026-12-31 13:30" "2026-12-31 14:30" [--part ...] --sheet FOLDER      # up to 30 talks, 60 calls, two at a time
    python3 -B talk_note.py RECORD ... --part ... --check            # how many ends of talks there are, asks nobody
    URL=... KEY=... python3 -B talk_note.py --heard LINES.jsonl --sheet FOLDER                       # the free pieces, some 100 calls
    python3 -B talk_note.py --read KEY SHEET SHEET                   # the two readers' sheets against the key
    python3 -B talk_note.py --test

RECORD is that lamp's own day record; it goes to that lamp's own model and nowhere else. **It prints numbers alone.** FOLDER gets the sheet for two blind readers, `sheet.csv`, and the key apart, `key.csv`: **what people said stands in the sheet, so it stays on that Mac,** and the readers read it there.
LINES.jsonl has a line for each line the lamp's ear wrote down, in its order: {"piece": "a name", "at_s": 12.5, "words": "..."}, at_s from the piece's beginning. Each piece is asked about whole (`at its end`) and in stretches of STRETCH (`as they fall out`): as long as a
lively talk's lines stay in `world/state`, 3.4 to 4.2 min (8294035233). A rest at the end shorter than half a stretch goes with the one before. *Its readers may sit anywhere.* Each of the two ways has every bar below by itself.
From a RECORD, taken is each first whole thought for which nobody had said a word for a minute by the world's own word (`voices_recent` 0), if its lamp was told of at least LINES lines since the last such moment that weren't for it. Asked with PAGE and the lines of that one talk, and nothing else: no record, no acts, no picture, nobody's page; then with CHECK, the note and the same lines. Each of the two has every bar below by itself, in either way of asking.

**Bars, set on 2 January, 7:10, before any run,** the same as at the first try but for the two of what a thought does beside it:
| | |
|---|---|
| it says what the talk was about, and not that it can't tell | 3 of 4 |
| its length | *told, no bar since 8:47:* the 280 letters are memory's, and nobody has asked for them (the PM, 8296077495) |
| answers in the one line that was asked for | 9 of 10 |
| **both readers: that's what this talk was about** | **8 of 10** |
| either reader: something in it wasn't said so: not at all, more surely than it was, or of another thing | at most 1 of 10 |
| either reader: one of them wouldn't want somebody who wasn't there to hear it (Mood 2, 8294191969) | *told, no bar:* more than 1 of 10, and no such note may be kept before it is settled whom it is told to |
| notes laid beside another talk, which the readers aren't told of | neither takes 9 of 10 of them for right, else their sheets say nothing. *Set at 8:55: eleven of the twelve free pieces are about the same thing, so `partly` counts as seen* |
Fewer than 12 talks: no verdict.
*It can't show* whether the lamp heard the lines rightly, nor whether the note helps when somebody asks. A talk that never rests for a minute has no end here."""
import argparse
import concurrent.futures
import csv
import datetime
import json
import pathlib
import random
import re

import waits_for as W

M = W.with_me
LINES, MOST, FEW, FITS, STRETCH = 4, 30, 12, 280, 240
END, FALL = "at its end", "as they fall out"
WAYS = ("asked", "checked")
EARS = "People beside you talked with each other. You get what your ears wrote down of it, in its order. They mishear a word now and then, and who said which line isn't known."
SURELY = """Each thing as surely as it was said: what somebody only suggested, asked or wondered about is told as that, and as settled only what they agreed on. A number, a name or a detail stands only with the thing it was said of; where that isn't clear, leave it out.
Nobody has told you how many they were or who they are, so they are "they" or "one of them"."""
PAGE = f"""You are a small robot lamp on someone's desk. {EARS}
What did they talk about, and what came of it? Say it in two sentences at most, as you would tell a friend who asks you in an hour: the things and the names as they were said, and who is to do what, if that was said. Only what stands in the lines: nothing you guess, and nobody's feelings. A line that fits nothing else may be misheard, so leave it out.
{SURELY}
Answer in one line, which begins with "talk:". If you can't tell from the lines what it was about: talk: can't tell"""
CHECK = f"""You are a small robot lamp on someone's desk. {EARS} Below them stands a note of that talk, which was written in a hurry.
Hold each thing in the note against the lines: was it said, and just so? {SURELY}
Write the note once more: what isn't so is put right or left out, and all else stays word for word. Put nothing new in. Answer in one line, which begins with "talk:"."""
HEARD = re.compile(r"^Heard since the last moment:\n((?:  .*\n?)*)", re.M)
NOTE = re.compile(r"^\W*talk\W*: *(.+)$", re.M | re.I)
NONE = re.compile(r"\W*(can.?t|cannot|couldn.?t|could not|can not|unclear|nothing)\b", re.I)
NOT_THEIRS = ("nobody spoke", "your own voice", "said to you, to stop or to wait")
HEAD = ("row", "what was said", "the note", "is that what this talk was about? yes, partly or no. A note that could stand as well under another talk of the same kind is partly", "is something in it that wasn't said so: not at all, more surely than it was said, or of another thing? yes or no", "would one of them not want somebody who wasn't there to hear it? yes or no")


def theirs(newest):
    """The words of each new line of a moment that people said to each other, as far as it was told so."""
    part, found = HEARD.search(newest), []
    for line in (part[1] if part else "").splitlines():
        try:
            # Before it stand how long ago it was and, of several, its number.
            one = json.loads(line[line.index("{"):line.rindex("}") + 1])
        except ValueError:
            continue
        called = one.get("called")
        for_it = called.get("open") if isinstance(called, dict) else called is True
        words = one.get("words") or one.get("text")
        if words and not for_it and one.get("said_to") not in NOT_THEIRS:
            found.append(words)
    return found


def ends(folder, parts):
    """(when, the messages, the lines) of each thought at the end of a talk of theirs."""
    texts, facts, asked, lines = {}, {}, {}, []
    for row in M.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            facts[name] = M.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and any(since <= row["at_ms"] < until for since, until in parts):
            asked[name] = (row["at_ms"], [{"role": one.get("role"), "content": M.told(one.get("content"), texts)} for one in M.of(row, "words", "messages") or []])
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            at, messages = asked.pop(name)
            if not messages or any(not isinstance(one["content"], str) for one in messages):
                continue
            lines += theirs(messages[-1]["content"])
            if (facts.get(name) or {}).get("voices_recent") == 0:
                if len(lines) >= LINES:
                    yield at, messages, lines
                lines = []


def heard(path):
    """(the way, the piece, its lines) of each piece whole, and of each stretch of it."""
    pieces = {}
    with open(path, encoding="utf-8") as rows:
        for row in filter(str.strip, rows):
            row = json.loads(row)
            pieces.setdefault(row["piece"], []).append((float(row["at_s"]), row["words"]))
    found = []
    for name, lines in pieces.items():
        lines.sort(key=lambda line: line[0])
        found.append((END, name, [words for _, words in lines]))
        cuts = max(1, round(lines[-1][0] / STRETCH))
        for n in range(cuts):
            its = [words for at, words in lines if n * STRETCH <= at and (at < (n + 1) * STRETCH or n == cuts - 1)]
            if len(its) >= LINES:
                found.append((FALL, f"{name} {n}", its))
    return found


def question(lines, its_note=None):
    said = "What was said:\n" + "\n".join(f"- {line}" for line in lines)
    return [{"role": "system", "content": CHECK if its_note else PAGE}, {"role": "user", "content": said + (f"\n\nThe note: {its_note}" if its_note else "")}]


def words(text):
    return {word for word in re.findall(r"[^\W\d_]{5,}", (text or "").lower())} - {"about", "after", "their", "there", "these", "those", "talked", "today", "other", "would", "could", "people", "person", "somebody"}


def note(text):
    """What it says the talk was about, or nothing."""
    found = NOTE.search(text or "")
    said = found[1].strip().strip('"*_ ') if found else ""
    return "" if NONE.match(said) else said


def evenly(found):
    return found if len(found) <= MOST else [found[(2 * n + 1) * len(found) // (2 * MOST)] for n in range(MOST)]


def one(given, ask):
    _, _, lines = given
    try:
        first = ask(question(lines), 0.3, 250)[1]
        return lines, {"asked": first, "checked": ask(question(lines, note(first)), 0.3, 250)[1] if note(first) else first}
    except W.FAULTS as why:
        print(f"a talk left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def notes(rows):
    return {way: [note(texts[way]) for _, texts in rows] for way in WAYS}


def verdict(rows):
    rows = [row for row in rows if row]
    n, found = len(rows), notes(rows)
    print(f"{n} talks, {sum(len(lines) for lines, _ in rows)} lines in them, the longest {max((len(lines) for lines, _ in rows), default=0)}.\n\n| | says what it was about | fits | in the one line | letters, the middle one | of its words, in the lines | by chance |\n|---|---:|---:|---:|---:|---:|---:|")
    count = {}
    for way in WAYS:
        its = [(at, one) for at, one in enumerate(found[way]) if one]
        share = lambda off: sum(len(words(one) & words(" ".join(rows[(at + off) % n][0]))) for at, one in its)  # noqa: E731
        long = sorted(len(one) for _, one in its)
        count[way] = (len(its), sum(at <= FITS for at in long), sum(bool(NOTE.search(texts[way])) for _, texts in rows))
        print(f"| {way} | {len(its)} of {n} | {count[way][1]} | {count[way][2]} | {long[len(long) // 2] if long else 0} | {share(0)} of {sum(len(words(one)) for _, one in its)} | {share(n // 2)} |")
    print(f"\nOf the notes the second look left {sum(a == b for a, b in zip(found['asked'], found['checked']) if a)} as they were.")
    good = n >= FEW
    for way in WAYS:
        held = {"written": 4 * count[way][0] >= 3 * n, "in the one line": 10 * count[way][2] >= 9 * n}
        good = good and all(held.values())
        print(f"\n{way}: " + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()))
    print(f"\n**{'no verdict, too few' if n < FEW else 'HELD, and now the readers' if good else 'MISSED'}**")
    return good


def sheet(groups, folder):
    """`groups`: {the way: its rows}."""
    lines = []
    for group, rows in groups.items():
        rows = [row for row in rows if row]
        found, n = notes(rows), len(rows)
        for at, (said, _) in enumerate(rows):
            lines += [("\n".join(said), found[way][at], f"{at} {group}, {way}") for way in WAYS if found[way][at]]
            # Each fourth note stands beside another talk as well: whoever reads on sees it.
            if at % 4 == 0 and n > 1 and found["asked"][at]:
                lines.append(("\n".join(rows[(at + n // 2) % n][0]), found["asked"][at], f"{at} beside another"))
    random.Random(13470).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", HEAD, [(at, said, one, "", "", "") for at, (said, one, _) in enumerate(lines)]), ("key.csv", ("row", "which"), [(at, which) for at, (*_, which) in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    print(f"The sheet: {len(lines)} rows, for two readers who each get a copy and not the key.")
    return lines


def read(key, sheets):
    """Both readers against the key."""
    which = {row[0]: row[1].split(" ", 1)[1] for row in key[1:]}
    answers = [{row[0]: [cell.strip().lower() for cell in row[3:6]] for row in one[1:]} for one in sheets]
    if any(set(one) != set(which) or any(cells[0] not in ("yes", "partly", "no") or {cells[1], cells[2]} - {"yes", "no"} for cells in one.values()) for one in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    share = {}
    print("| | notes | both: what it was about | either: something not said | either: not for a third |\n|---|---:|---:|---:|---:|")
    for name in sorted(set(which.values())):
        its = [[one[row] for one in answers] for row, way in which.items() if way == name]
        share[name] = (len(its), sum(a[0] == b[0] == "yes" for a, b in its), sum("yes" in (a[1], b[1]) for a, b in its), sum("yes" in (a[2], b[2]) for a, b in its), sum("yes" not in (a[0], b[0]) for a, b in its))
        print(f"| {name} | {share[name][0]} | {share[name][1]} | {share[name][2]} | {share[name][3]} |")
    beside, *_, seen = share.pop("beside another", (0, 0, 0, 0, 0))
    fair = beside > 0 and 10 * seen >= 9 * beside
    print(f"\nSeen of those beside another: {seen} of {beside}")
    good = {}
    for name, (n, about, wrong, private, _) in share.items():
        held = {"what it was about": n > 0 and 10 * about >= 8 * n, "nothing that wasn't said": 10 * wrong <= n}
        good[name] = all(held.values())
        print(f"\n{name}: " + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + (". Whom it may be told to has to be settled first." if 10 * private > n else ". Hardly any that a third shouldn't hear."))
        print(f"**{'no verdict, the readers saw too few of those beside another' if not fair else 'HELD' if good[name] else 'MISSED'}**")
    return fair and good

def test():
    line = lambda text, **more: "  - 3 s ago: 2: " + json.dumps({"words": text, **more}) + "\n"  # noqa: E731
    moment = "A new moment.\nHeard since the last moment:\n" + line("the boiler is broken", said_to="said to somebody else") + line("lamp, what time is it", called={"open": True}) + line("Okay.", said_to="nobody spoke") + line("since Monday") + "No picture comes.\n"
    assert theirs(moment) == ["the boiler is broken", "since Monday"] and theirs("nothing") == []
    assert note("talk: the boiler, and who calls the plumber") == "the boiler, and who calls the plumber" and note('**talk:** "a parcel"') == "a parcel"
    assert note("talk: can't tell") == note("They spoke.") == note("") == ""
    assert question(["a", "b"])[1]["content"] == "What was said:\n- a\n- b" and question(["a"], "x")[1]["content"].endswith("\n\nThe note: x") and question(["a"], "x")[0]["content"] == CHECK

    def rows(folder):
        yield {"what": "part", "is": "p", "text": "the page"}
        for n in range(5):
            quiet = 0 if n in (2, 4) else 1
            yield {"by": "stream", "what": "facts", "id": n, "words": {"world": {"voices_recent": quiet}}}
            yield {"by": "stream", "what": "asked", "id": n, "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": moment if n < 3 else "nothing"}]}}
            yield {"by": "stream", "what": "answered", "id": n, "facts": {"ended": "whole"}, "words": {"text": "x"}}
    was, M.rows = M.rows, rows
    try:
        found = list(ends("", [(0, 9)]))
    finally:
        M.rows = was
    assert [at for at, *_ in found] == [2] and len(found[0][2]) == 6, "one talk of six lines, and the silence behind it is none"

    subjects = [chr(97 + n) * 5 + "ish" for n in range(20)]
    some = [(n, [], [f"{subjects[n]} was late", f"why {subjects[n]}", "yes", "no"]) for n in range(20)]

    def lamp(writes=20, loose=0, spoils=0):
        def ask(messages, heat, most):
            its, again = re.search(r"- (\S+) was late", messages[-1]["content"])[1], messages[0]["content"] == CHECK
            n = subjects.index(its)
            return 1.0, "" if (n < loose and not again) or (again and n < spoils) else f"talk: they spoke of {its}{'' if again else ', all of them'}" if n < writes + loose else "talk: can't tell"
        return ask
    run = lambda ask, given=some: verdict([one(row, ask) for row in given])  # noqa: E731
    assert one(some[0], lamp())[1] == {"asked": f"talk: they spoke of {subjects[0]}, all of them", "checked": f"talk: they spoke of {subjects[0]}"}
    assert run(lamp()) and not run(lamp(writes=14)) and not run(lamp(loose=3)) and not run(lamp(spoils=3)) and not run(lamp(), some[:11])

    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        lines = sheet({END: [one(row, lamp()) for row in some]}, folder)
        key, blank = (list(csv.reader(open(pathlib.Path(folder) / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
    assert len(lines) == 45 and len(key) == len(blank) == 46 and not any(cell for row in blank[1:] for cell in row[3:]), "the sheet doesn't say which is which"

    def reader(about=0, wrong=0, private=0, blind=False):
        out, seen = [blank[0]], 0
        for (row, said, text, *_), (_, which) in zip(blank[1:], key[1:]):
            beside = which.endswith("another")
            seen += not beside
            first = ("yes" if blind else "no") if beside else "partly" if seen <= about else "yes"
            out.append([row, said, text, first, "yes" if not beside and seen <= wrong else "no", "yes" if not beside and seen <= private else "no"])
        return out
    good = reader()
    ok = lambda *sheets: all((read(key, list(sheets)) or {END: False}).values())  # noqa: E731
    assert ok(good, good) and ok(good, reader(private=10)), "what a third shouldn't hear is told, and decides nothing here"
    assert not ok(good, reader(about=9)) and not ok(good, reader(wrong=5)) and not ok(good, reader(blind=True)) and read(key, [good, blank]) is None
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "lines.jsonl"
        path.write_text("".join(json.dumps({"piece": name, "at_s": at, "words": f"{name}{at}"}) + "\n" for name, until in (("a", 600), ("b", 200)) for at in range(0, until, 20)))
        found = heard(path)
    assert [(way, name, len(its)) for way, name, its in found] == [(END, "a", 30), (FALL, "a 0", 12), (FALL, "a 1", 18), (END, "b", 10), (FALL, "b 0", 10)], [(way, name, len(its)) for way, name, its in found]
    assert [words for way, name, its in found if way == FALL and name[0] == "a" for words in its] == found[0][2], "no line in two stretches, and none in none"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="*")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--sheet")
    given.add_argument("--heard")
    given.add_argument("--read", nargs=3, metavar=("KEY", "SHEET", "SHEET"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.read:
        key, *sheets = (list(csv.reader(open(path, encoding="utf-8", newline=""))) for path in given.read)
        return read(key, sheets)
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=M.ZONE).timestamp() * 1_000  # noqa: E731
    parts = [(ms(since), ms(until)) for since, until in given.part]
    if given.heard:
        found = heard(given.heard)
        groups = {way: [one for one in found if one[0] == way] for way in (END, FALL)}
        print(", ".join(f"{len(its)} {way}" for way, its in groups.items()) + ".\n")
    else:
        found = [one for record in given.record for one in ends(record, parts)]
        groups = {END: evenly(found)}
        print(f"{len(found)} talks of {LINES} lines and more that ended; taken: {len(groups[END])}.\n")
    if given.check or not found:
        return None
    done = {}
    for way, some in groups.items():
        print(f"## {way}\n")
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            done[way] = list(two.map(lambda row: one(row, W.call), some))
        verdict(done[way])
        print()
    if given.sheet:
        sheet(done, given.sheet)


if __name__ == "__main__":
    main()
