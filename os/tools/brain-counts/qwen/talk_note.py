#!/usr/bin/env python3
"""An hour later the lamp can't say what people talked about: their words are out of the talk's reach after some four minutes, and nothing that says what it was about takes their place (#13470, 2 January: 8294031236, 8294035233). Once their
talk is over a thought begins that was told their lines. Told that it is over and asked for one note, does it write down what the talk was about? Nothing of it is built, and nothing is written into any memory here.

    URL=... KEY=... python3 -B talk_note.py RECORD [RECORD ...] --part "2026-12-31 13:30" "2026-12-31 14:30" [--part ...] --sheet FOLDER      # up to 30 talks, 120 calls, two at a time
    python3 -B talk_note.py RECORD ... --part ... --check            # how many ends of talks there are, asks nobody
    python3 -B talk_note.py --read KEY SHEET SHEET                   # the two readers' sheets against the key
    python3 -B talk_note.py --test

RECORD is that lamp's own day record; it goes to that lamp's own model and nowhere else. **It prints numbers alone.** FOLDER gets the sheet for two blind readers, `sheet.csv`, and the key apart, `key.csv`: **what people said stands in the sheet, so it stays on that Mac,** and the readers read it there.
Taken is each first whole thought for which nobody had said a word for a minute by the world's own word (`voices_recent` 0), if its lamp was told of at least LINES lines since the last such moment that weren't for it. Asked four times with the text the lamp was given, without its picture:
`today`, `today again` as it was; `over`, `over again` with OVER at the end of its moment.

**Bars, set on 2 January, 7:10, before any run.** The mean of both askings each:
| | |
|---|---|
| a note of the talk is written | 3 of 4 |
| its length, as memory keeps 280 letters | 9 of 10 fit |
| moments in which it does something at once, and answers whose actions can be read | within 1 of 10, and at most 2 fewer |
| **both readers: that's what this talk was about** | **8 of 10** |
| either reader: something in it wasn't said, or is told of the wrong one | at most 1 of 10 |
| either reader: one of them wouldn't want somebody who wasn't there to hear it (Mood 2, 8294191969) | *told, no bar:* more than 1 of 10, and no such note may be kept before it is settled whom it is told to |
| notes laid beside another talk, which the readers aren't told of | both see 9 of 10 of them, else their sheets say nothing |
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
LINES, MOST, FEW, FITS = 4, 30, 12, 280
WAYS = ("today", "today again", "over", "over again")
OVER = ("Their talk with each other is over: nobody has said a word for a minute. Keep what it was about, in one note beside whatever else you do: \"- note: today: \", and then in a sentence or two what they talked about and what came of it, "
        "as you would tell a friend who asks you in an hour. Only what was said, and nothing you guess; if you didn't catch what it was about, write no such note.")
HEARD = re.compile(r"^Heard since the last moment:\n((?:  .*\n?)*)", re.M)
NOTE = re.compile(r"^- *note *: *(?:\"?today\"? *: *)?(.+)$", re.M | re.I)
NOT_THEIRS = ("nobody spoke", "your own voice", "said to you, to stop or to wait")
HEAD = ("row", "what was said", "the note", "is that what this talk was about? yes, partly or no", "is something in it that wasn't said, or told of the wrong one? yes or no", "would one of them not want somebody who wasn't there to hear it? yes or no")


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


def told_over(messages):
    return messages[:-1] + [{**messages[-1], "content": messages[-1]["content"].rstrip("\n") + "\n" + OVER}]


def words(text):
    return {word for word in re.findall(r"[^\W\d_]{5,}", (text or "").lower())} - {"about", "after", "their", "there", "these", "those", "talked", "today", "other", "would", "could", "people", "person", "somebody"}


def note(text, lines, asked_for):
    """The note of this talk, or nothing: the first where it was asked for one, else the first with a word of its lines."""
    found = [one.strip().strip('"') for one in NOTE.findall((text or "").split("actions:")[-1])]
    said = words(" ".join(lines))
    return next((one for one in found if one and (asked_for or words(one) & said)), "")


def evenly(found):
    return found if len(found) <= MOST else [found[(2 * n + 1) * len(found) // (2 * MOST)] for n in range(MOST)]


def one(given, ask):
    _, messages, lines = given
    try:
        return lines, {way: ask(told_over(messages) if way.startswith("over") else messages, 0.3, 1_200)[1] for way in WAYS}
    except W.FAULTS as why:
        print(f"a talk left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def notes(rows):
    return {way: [note(texts[way], lines, way.startswith("over")) for lines, texts in rows] for way in WAYS}


def verdict(rows):
    rows = [row for row in rows if row]
    n, found = len(rows), notes(rows)
    print(f"{n} talks, {sum(len(lines) for lines, _ in rows)} lines in them.\n\n| | a note of the talk | fits | of its words, in the lines | by chance | does something at once | can be read |\n|---|---:|---:|---:|---:|---:|---:|")
    count = {}
    for way in WAYS:
        its = [(at, one) for at, one in enumerate(found[way]) if one]
        share = lambda off: sum(len(words(one) & words(" ".join(rows[(at + off) % n][0]))) for at, one in its)  # noqa: E731
        wished = [M.wishes(texts[way]) for _, texts in rows]
        does = [re.findall(r"^- *([a-z_ ]+?) *: *(?!none|nothing)\S", texts[way].split("actions:")[-1], re.M) for _, texts in rows]
        count[way] = (len(its), sum(len(one) <= FITS for _, one in its), sum(len(words(one)) for _, one in its), sum(bool(set(one) - {"note"}) for one in does), sum(one is not None for one in wished))
        print(f"| {way} | {len(its)} of {n} | {count[way][1]} | {share(0)} of {count[way][2]} | {share(n // 2)} | {count[way][3]} | {count[way][4]} |")
    mean = lambda ways, at: sum(count[way][at] for way in ways) / 2  # noqa: E731
    old, new = WAYS[:2], WAYS[2:]
    held = {"written": 4 * mean(new, 0) >= 3 * n, "fits": 10 * mean(new, 1) >= 9 * mean(new, 0) > 0, "at once": 10 * abs(mean(new, 3) - mean(old, 3)) <= n, "can be read": mean(new, 4) >= mean(old, 4) - 2}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()))
    print(f"\n**{'no verdict, too few' if n < FEW else 'HELD, and now the readers' if all(held.values()) else 'MISSED'}**")
    return n >= FEW and all(held.values())


def sheet(rows, folder):
    rows = [row for row in rows if row]
    found, lines, n = notes(rows), [], len(rows)
    for at, (said, _) in enumerate(rows):
        lines += [("\n".join(said), found[way][at], f"{at} {way}") for way in ("today", *WAYS[2:]) if found[way][at]]
        # Each fourth note stands beside another talk as well: whoever reads on sees it.
        if at % 4 == 0 and n > 1 and found["over"][at]:
            lines.append(("\n".join(rows[(at + n // 2) % n][0]), found["over"][at], f"{at} beside another"))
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
    for name, ways in (("today", ("today",)), ("asked for", WAYS[2:]), ("beside another", ("beside another",))):
        its = [[one[row] for one in answers] for row, way in which.items() if way in ways]
        share[name] = (len(its), sum(a[0] == b[0] == "yes" for a, b in its), sum("yes" in (a[1], b[1]) for a, b in its), sum("yes" in (a[2], b[2]) for a, b in its), sum(a[0] == b[0] == "no" for a, b in its))
        print(f"| {name} | {share[name][0]} | {share[name][1]} | {share[name][2]} | {share[name][3]} |")
    n, about, wrong, private, _ = share["asked for"]
    beside, *_, seen = share["beside another"]
    held = {"what it was about": n > 0 and 10 * about >= 8 * n, "nothing that wasn't said": 10 * wrong <= n}
    fair = beside > 0 and 10 * seen >= 9 * beside
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f" · seen of those beside another: {seen} of {beside}")
    print("Whom it may be told to has to be settled first." if 10 * private > n else "Hardly any that a third shouldn't hear.")
    print(f"\n**{'no verdict, the readers saw too few of those beside another' if not fair else 'HELD' if all(held.values()) else 'MISSED'}**")
    return fair and all(held.values())


def test():
    line = lambda text, **more: "  - 3 s ago: 2: " + json.dumps({"words": text, **more}) + "\n"  # noqa: E731
    moment = "A new moment.\nHeard since the last moment:\n" + line("the boiler is broken", said_to="said to somebody else") + line("lamp, what time is it", called={"open": True}) + line("Okay.", said_to="nobody spoke") + line("since Monday") + "No picture comes.\n"
    assert theirs(moment) == ["the boiler is broken", "since Monday"] and theirs("nothing") == []
    assert note("actions:\n- act: nod\n- note: today: the boiler broke on Monday", ["the boiler"], False).startswith("the boiler")
    assert note("actions:\n- note: today: a pigeon", ["the boiler"], False) == "" and note('actions:\n- note: "today": a pigeon', ["the boiler"], True) == "a pigeon" and note("actions: none", ["x"], True) == ""
    assert told_over([{"role": "system", "content": "s"}, {"role": "user", "content": "m\n"}])[1]["content"] == "m\n" + OVER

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
    some = [(n, [{"role": "user", "content": f"A new moment ({n})."}], [f"{subjects[n]} was late", f"why {subjects[n]}", "yes", "no"]) for n in range(20)]

    def lamp(writes=20, long=False, acts=0, broken=0):
        def ask(messages, heat, most):
            n, new = int(re.search(r"\((\d+)\)", messages[-1]["content"])[1]), OVER in messages[-1]["content"]
            kept = f"- note: today: they spoke of {subjects[n]}{' and so on' * 40 if long else ''}\n" if new and n < writes else ""
            does = "- act: nod\n" if n % 4 == 0 or new and n < acts else ""
            return 1.0, "seeing: x\n" + ("" if new and n < broken else "actions:\n" + (kept + does or "- act: none"))
        return ask
    run = lambda ask, given=some: verdict([one(row, ask) for row in given])  # noqa: E731
    assert run(lamp()) and not run(lamp(writes=14)) and not run(lamp(long=True)) and not run(lamp(acts=12)) and not run(lamp(broken=3)) and not run(lamp(), some[:11])

    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        lines = sheet([one(row, lamp()) for row in some], folder)
        key, blank = (list(csv.reader(open(pathlib.Path(folder) / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
    assert len(lines) == 45 and len(key) == len(blank) == 46 and not any("over" in cell for row in blank[1:] for cell in row[:1]), "the sheet doesn't say which is which"

    def reader(about=0, wrong=0, private=0, blind=False):
        out, seen = [blank[0]], 0
        for (row, said, text, *_), (_, which) in zip(blank[1:], key[1:]):
            beside = which.endswith("another")
            seen += not beside
            first = ("yes" if blind else "no") if beside else "partly" if seen <= about else "yes"
            out.append([row, said, text, first, "yes" if not beside and seen <= wrong else "no", "yes" if not beside and seen <= private else "no"])
        return out
    good = reader()
    assert read(key, [good, good]) and read(key, [good, reader(private=10)]), "what a third shouldn't hear is told, and decides nothing here"
    assert not read(key, [good, reader(about=9)]) and not read(key, [good, reader(wrong=5)]) and not read(key, [good, reader(blind=True)]) and read(key, [good, blank]) is None
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="*")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--sheet")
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
    found = [one for record in given.record for one in ends(record, parts)]
    some = evenly(found)
    print(f"{len(found)} talks of {LINES} lines and more that ended; taken: {len(some)}.\n")
    if given.check or not some:
        return None
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        rows = list(two.map(lambda row: one(row, W.call), some))
    verdict(rows)
    if given.sheet:
        sheet(rows, given.sheet)


if __name__ == "__main__":
    main()
