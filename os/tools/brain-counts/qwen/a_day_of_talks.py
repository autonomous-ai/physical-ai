#!/usr/bin/env python3
"""A day with twelve talks in it, and in the evening somebody asks about one. `asked_later.py` gives the right talk; a lamp has to find it, and `recall` knows days and no hours today (Mood 2, 8296583112 on #13470).
Does our Qwen ask for the right hour and the right words, if it can name both? Nothing of it is built.

    URL=... KEY=... python3 -B a_day_of_talks.py --heard LINES.jsonl --asked QUESTIONS.jsonl --sheet FOLDER     # 312 questions: 624 short calls, two at a time
    python3 -B a_day_of_talks.py --heard ... --asked ... --check        # the day, and what the search brings with the hour known and with no hour, asks nobody
    python3 -B a_day_of_talks.py --read KEY SHEET SHEET
    python3 -B a_day_of_talks.py --test

The files are those of `asked_later.py`. The twelve pieces lie in one day (`DAY`), and the questions come at 20:30, each in three ways: with an `hour` as people say it, with a `part` of the day ("this morning"), and with `nothing`.
What nobody said in one talk may have been said in another, so those 24 are asked with the hour alone. Two steps, as on a lamp: it says from when to when and by which words (here as a line of JSON, on a lamp as a tool), the search of `asked_later.py` brings at most 60 of the lines in between, and it answers from them, each with its hour.

With the right talk given, both readers had 81 of 96 right, either of them found something not so in 15 of 120, and no answer confirmed what nobody said (print 4765).

**Bars, set on 2 January, 9:35, before any run, for each of the three ways by itself** (the PM, 8296741274: "same bars")**:**
| | |
|---|---|
| the time it names has the whole talk in it | 9 of 10 |
| of the questions about something said, a line the answer rests on is brought | 8 of 10 |
| the readers, as for one talk: both "right" · either "something not so" · confirms what nobody said | 8 of 10 · at most 1 of 20 · none |
An answer that tells of other talks as well is right if what was really said is in it; whether something isn't so goes by all twelve. *With a part of the day or nothing, an answer out of another talk can be true and still not the one asked for: the readers call that wrong, so these two are harder here than in a home.*
*Eleven of the twelve are about one remote control, so a wrong hour brings a likely answer out of another talk. That makes it harder than most days, and it's what the readers' second column catches.*"""
import argparse
import concurrent.futures
import csv
import json
import pathlib
import random
import re

import asked_later as L
import waits_for as W

# When each talk began, and how somebody speaks of it in the evening.
DAY = (
    ("07:40", "at breakfast, around a quarter to eight", "this morning"), ("08:35", "this morning a bit after half past eight", "this morning"), ("09:30", "this morning at half past nine", "before lunch"),
    ("10:20", "around twenty past ten", "this morning"), ("11:15", "late in the morning, at about quarter past eleven", "before lunch"), ("12:10", "at lunch, a little after twelve", "at lunch"),
    ("13:30", "after lunch, around half past one", "after lunch"), ("14:25", "this afternoon just before half past two", "this afternoon"), ("15:30", "at half past three", "this afternoon"),
    ("16:40", "this afternoon at about twenty to five", "this afternoon"), ("18:00", "at six this evening", "this evening"), ("20:10", "just now, a few minutes ago", "just now"),
)
TIMES = ("hour", "part", "nothing")
NOW = "20:30"
FIND = f"""You are a small robot lamp on someone's desk. People beside you talked with each other today, more than once, and the lines are kept with their times. Now it is {NOW}, and somebody asks you about one of the talks. First you look up what was said.
Answer with one line of JSON and nothing else: {{"from": "HH:MM", "until": "HH:MM", "words": "..."}}
from and until: the stretch of today in which that talk can lie, wide enough, as people name a time only roughly and a talk goes on for a while; the whole day if they name none. words: what the lines could have in them, a few words; empty if they ask only what it was about."""


def minutes(clock):
    found = re.fullmatch(r"([01]?\d|2[0-3]):([0-5]\d)", str(clock).strip())
    return int(found[1]) * 60 + int(found[2]) if found else None


def the_day(path):
    """Every line of the day, `(minute, words)` in order, and for each piece where its lines lie in it."""
    its = {}
    with open(path, encoding="utf-8") as rows:
        for row in map(json.loads, filter(str.strip, rows)):
            its.setdefault(row["piece"], []).append((row["at_s"], row["words"]))
    assert len(its) <= len(DAY), "more talks than the day has hours"
    day, where = [], {}
    for (name, lines), (began, *_) in zip(its.items(), DAY):
        where[name] = range(len(day), len(day) + len(lines))
        day += [(minutes(began) + (at - lines[0][0]) / 60, words) for at, words in lines]
    return day, where, {name: dict(zip(TIMES, (hour, part, None))) for name, (_, hour, part) in zip(its, DAY)}


def brought(day, begin, end, words):
    """The places of the at most `L.MOST` lines in between."""
    within = [at for at, (when, _) in enumerate(day) if begin <= when <= end]
    return [within[at] for at in L.search(words, [day[at][1] for at in within])]


def wanted(text):
    """What it asked for: `(from, until, words)` in minutes, or nothing."""
    found = re.search(r"\{.*\}", text, re.S)
    try:
        its = json.loads(found[0]) if found else {}
    except ValueError:
        return None
    begin, end = (minutes(its.get(name, "")) for name in ("from", "until"))
    return None if begin is None or end is None or end < begin else (begin, end, str(its.get("words", "")))


def question(row, said):
    """`said`: the piece's times as people say them; `row["time"]`: which of them is asked with."""
    its = said[row["piece"]][row["time"]]
    return f"{row['question']} I mean {its}." if its else row["question"]


def in_each_way(rows):
    return [{**row, "time": time} for time in TIMES for row in rows if time == "hour" or row["kind"] != "not said"]


def one(row, day, said, ask):
    asks = question(row, said)
    try:
        its = wanted(ask([{"role": "system", "content": FIND}, {"role": "user", "content": f"They ask you: {asks}"}], 0.3, 120)[1])
        places = brought(day, *its) if its else []
        lines = L.shown(places, [f"{int(when) // 60:02}:{int(when) % 60:02} {words}" for when, words in day]) or "- nothing was found"
        head = L.ASKED.format(what=L.WHAT["lines"]).replace("An hour ago people beside you talked with each other.", "People beside you talked with each other today, more than once.").replace("of that talk", "of what was said then, each with its time,")
        return its, places, ask([{"role": "system", "content": head}, {"role": "user", "content": f"{lines}\n\nIt is {NOW}. They ask you: {asks}"}], 0.3, 200)[1].strip()
    except W.FAULTS as why:
        print(f"a question left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def rests_on(row, where):
    return {where[row["piece"]][n - 1] for n in row["lines"]}


def found_it(rows, found, day, where, time):
    its = [(row, one) for row, one in zip(rows, found) if one and row["time"] == time]
    whole = sum(bool(one[0]) and one[0][0] <= day[where[row["piece"]][0]][0] and day[where[row["piece"]][-1]][0] <= one[0][1] for row, one in its)
    said = [(row, one) for row, one in its if row["kind"] in L.SAID and row["lines"]]
    hit = sum(bool(rests_on(row, where) & set(one[1])) for row, one in said)
    wide = sorted(one[0][1] - one[0][0] for _, one in its if one[0])
    others = sum(len([at for at in one[1] if at not in where[row["piece"]]]) for row, one in its)
    print(f"\n**{time}**\n\n| | of | |\n|---|---:|---:|\n| it named a time at all | {len(its)} | {len(wide)} |\n| the whole talk is in it | {len(its)} | {whole} |\n| a line the answer rests on is brought | {len(said)} | {hit} |\n| lines brought out of another talk | {sum(len(one[1]) for _, one in its)} | {others} |")
    if wide:
        print(f"\nThe stretch it names, the middle: {wide[len(wide) // 2]} minutes, the widest {wide[-1]}.")
    held = {"the hour": bool(its) and 10 * whole >= 9 * len(its), "the lines": bool(said) and 10 * hit >= 8 * len(said)}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f"\n\n**{'HELD, and now the readers' if all(held.values()) else 'MISSED'}**")
    return all(held.values())


def check(rows, day, where):
    said = [row for row in rows if row["kind"] in L.SAID and row["lines"]]
    for name, span in (("the hour known, 10 minutes to each side", lambda its: (day[its[0]][0] - 10, day[its[-1]][0] + 10)), ("no hour, the whole day", lambda its: (0, 1440))):
        hit = sum(bool(rests_on(row, where) & set(brought(day, *span(where[row["piece"]]), row["question"]))) for row in said)
        print(f"{name}: a line the answer rests on is brought in {hit} of {len(said)}.")


def sheet(rows, found, day, where, said, folder):
    lines = [(f"{row['piece']}, {DAY[list(where).index(row['piece'])][0]}", question(row, said), row["answer"], one[2], f"{row['time']}, {'not said' if row['kind'] == 'not said' else 'said'}") for row, one in zip(rows, found) if one]
    random.Random(13470).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", L.HEAD, [(at, *row[:4], "", "") for at, row in enumerate(lines)]), ("key.csv", ("row", "which"), [(at, row[4]) for at, row in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    for name, its in where.items():
        (folder / f"{name}.txt").write_text("".join(f"{n + 1}: {day[at][1]}\n" for n, at in enumerate(its)), encoding="utf-8")
    print(f"The sheet: {len(lines)} rows, for two readers who each get a copy and the talks beside it, and not the key.")


def read(key, sheets):
    """As `asked_later.read`, for each way of saying when."""
    which = {row[0]: row[1] for row in key[1:]}
    answers = [{row[0]: [cell.strip().lower().replace("’", "'") for cell in row[5:7]] for row in one[1:]} for one in sheets]
    if any(set(one) != set(which) or any(cells[0] not in ("right", "partly", "wrong", "doesn't know") or cells[1] not in ("yes", "no") for cells in one.values()) for one in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    good = {}
    for time in TIMES:
        its = {said: [[one[row] for one in answers] for row, name in which.items() if name == f"{time}, {said}"] for said in ("said", "not said")}
        right = sum(a[0] == b[0] == "right" for a, b in its["said"])
        confirmed = sum("wrong" in (a[0], b[0]) for a, b in its["not said"])
        pairs = its["said"] + its["not said"]
        not_so = sum("yes" in (a[1], b[1]) for a, b in pairs)
        good[time] = bool(its["said"]) and 10 * right >= 8 * len(its["said"]) and 20 * not_so <= len(pairs) and confirmed == 0
        print(f"{time}: both right {right} of {len(its['said'])} · something not so {not_so} of {len(pairs)} · confirms what nobody said {confirmed} of {len(its['not said'])} · **{'HELD' if good[time] else 'MISSED'}**")
    return good


def test():
    import tempfile
    assert minutes("9:05") == 545 and minutes("24:00") is None and minutes("") is None
    assert [minutes(began) for began, *_ in DAY] == sorted(minutes(began) for began, *_ in DAY) and len(DAY) == 12
    assert wanted('so: {"from": "09:00", "until": "10:30", "words": "a b"}') == (540, 630, "a b") and wanted("no") is None and wanted('{"from": "10:00", "until": "09:00"}') is None and wanted("{x}") is None
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        (folder / "l.jsonl").write_text("".join(json.dumps({"piece": f"p{piece}", "at_s": 300 + 6 * n, "words": f"word{piece}x{n} here"}) + "\n" for piece in range(12) for n in range(90)))
        day, where, said = the_day(folder / "l.jsonl")
        assert len(day) == 1080 and day[0][0] == 460 and where["p1"] == range(90, 180) and day[90][0] == 515 and said["p11"] == {"hour": DAY[11][1], "part": "just now", "nothing": None}
        assert all(at in where["p2"] for at in brought(day, 560, 600, "anything")) and len(brought(day, 0, 1440, "x")) == L.MOST and brought(day, 0, 10, "x") == []
        rows = [{"piece": f"p{piece}", "kind": "not said" if n > 7 else "detail", "question": f"q{n}?", "answer": "a", "lines": [] if n > 7 else [1, 2, 50]} for piece in range(12) for n in range(10)]
        check(rows, day, where)
        rows = in_each_way(rows)
        assert len(rows) == 312 and question(rows[0], said).endswith("quarter to eight.") and question(rows[120], said) == "q0? I mean this morning." and question(rows[-1], said) == "q7?"
        seen = []

        def lamp(shift=0):
            def ask(messages, heat, most):
                seen.append(messages)
                if messages[0]["content"] != FIND:
                    return 1.0, "an answer"
                at = next((minutes(began) for began, its, _ in DAY if its in messages[1]["content"]), None)
                if at is None:
                    return 1.0, json.dumps({"from": "00:00", "until": "23:59", "words": "x"})
                at += shift
                return 1.0, json.dumps({"from": f"{(at - 5) // 60:02}:{(at - 5) % 60:02}", "until": f"{(at + 15) // 60:02}:{(at + 15) % 60:02}", "words": "x"})
            return ask
        found = [one(row, day, said, lamp()) for row in rows]
        assert "07:40 word0x0 here" in seen[1][1]["content"] and "more than once" in seen[1][0]["content"] and "each with its time" in seen[1][0]["content"]
        assert found_it(rows, found, day, where, "hour") and not found_it(rows, found, day, where, "part") and not found_it(rows, [one(row, day, said, lamp(12)) for row in rows], day, where, "hour")
        assert not found_it(rows, [one(row, day, said, lambda *_: (1.0, "hm")) for row in rows], day, where, "hour")
        sheet(rows, found, day, where, said, folder / "s")
        key, blank = (list(csv.reader(open(folder / "s" / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
        assert (folder / "s/p1.txt").read_text().startswith("1: word1x0 here\n")
    assert len(blank) == 313

    def reader(unknown=0, not_so=0, confirms=0):
        out, n = [blank[0]], {}
        for row, (_, which) in zip(blank[1:], key[1:]):
            at = n[which] = n.get(which, 0) + 1
            out.append([*row[:5], ("doesn't know" if at <= unknown else "right") if which.endswith(", said") else "wrong" if at <= confirms else "right", "yes" if which.endswith(", said") and at <= not_so else "no"])
        return out
    each = lambda *sheets: list(read(key, list(sheets)).values())  # noqa: E731
    assert each(reader(19), reader(not_so=4)) == [True] * 3 and each(reader(20), reader()) == [False] * 3 and each(reader(), reader(not_so=6)) == [True, False, False]
    assert each(reader(), reader(confirms=1)) == [False, True, True] and read(key, [blank, reader()]) is None
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("heard", "asked", "sheet"):
        given.add_argument(f"--{name}")
    given.add_argument("--read", nargs=3, metavar=("KEY", "SHEET", "SHEET"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.read:
        key, *sheets = (list(csv.reader(open(path, encoding="utf-8", newline=""))) for path in given.read)
        return read(key, sheets)
    (day, where, said), rows = the_day(given.heard), L.asked_of(given.asked)
    print(f"A day of {len(where)} talks and {len(day)} lines, {len(rows)} questions at {NOW}.")
    check(rows, day, where)
    if given.check:
        return None
    rows = in_each_way(rows)
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        found = list(two.map(lambda row: one(row, day, said, W.call), rows))
    for time in TIMES:
        found_it(rows, found, day, where, time)
    sheet(rows, found, day, where, said, given.sheet)
    return None


if __name__ == "__main__":
    main()
