#!/usr/bin/env python3
"""A day with twelve talks in it, and in the evening somebody asks about one. `asked_later.py` gives the right talk; a lamp has to find it, and `recall` knows days and no hours today (Mood 2, 8296583112 on #13470).
Here our Qwen only says what the question itself tells of the time, the clock leaves the talks, and the search does the rest. Nothing of it is built.

    URL=... KEY=... python3 -B a_day_of_talks.py --heard LINES.jsonl --asked QUESTIONS.jsonl --sheet FOLDER     # 312 questions: 624 short calls, two at a time
    python3 -B a_day_of_talks.py --heard ... --asked ... --check        # the day, and what the search brings with the hour known and with no hour, asks nobody
    python3 -B a_day_of_talks.py --read KEY SHEET SHEET
    python3 -B a_day_of_talks.py --test

The files are those of `asked_later.py`. The twelve pieces lie in one day (`DAY`), and the questions come at 20:30, each in three ways: with an `hour` as people say it, with a `part` of the day ("this morning"), and with `nothing`.
What nobody said in one talk may have been said in another, so those 24 are asked with the hour alone.

The first try let it name from when to when, and its own words for the search (print 4766): a line the answer rests on came in 80 of 96 with an hour, 68 with a part of the day, 54 with nothing, and by the question's own words it would have been 92, 77 and 65. The second let it choose from a list of the day's talks (print 4768): 86, 70 and 18, and its added words brought nothing. Had the clock alone chosen: 94, 81 and 74 (the 91 told at first parted "this morning" from "before lunch", which no clock does). *A small model guesses badly which talk somebody means.* So now, in two steps:
- **it says what stands in the question** (`WHEN`): an hour, a part of the day, or neither. `left` takes all talks that this leaves: by an hour those within half an hour of it, or else the nearest; by "just now" the last; by neither all of them
- **the search goes by the question's own words and by their meaning** (`meaning.json`, made once by `meaning_order.py` with the lamp's own small model), the two ranked together as memory does; at most 60 lines, each under its talk
- it answers from them, **or asks back which talk is meant**, where several fit and nothing tells which

**Bars, set on 2 January, 10:07 (the PM, 8297489616), before this try, for the hour and for the part of the day each by itself; with nothing named all of it is only told:**
| | |
|---|---|
| the talk meant is among those left | 9 of 10 |
| of the questions about something said, a line the answer rests on is brought | 8 of 10 |
| the readers, of the answers that don't ask back: both "right" · either "something not so" · confirms what nobody said | 8 of 10 · at most 1 of 20 · none |
| it asks back though an hour was named | at most 1 of 20 |
How often it asks back with a part of the day or nothing is told: a friend would, and the PM counts it as its own word (8297231900). An answer that tells of other talks as well is right if what was really said is in it; whether something isn't so goes by all twelve.
*Eleven of the twelve are about one remote control, so a wrong talk brings a likely answer. That makes it harder than most days, and it's what the readers' second column catches.*"""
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
PARTS = {"morning": (300, 720), "midday": (660, 840), "afternoon": (720, 1080), "evening": (1020, 1440), "just now": None}
WHEN = f"""Somebody asks about a talk of today. Say what their sentence itself tells of the time of that talk. Don't answer the question and don't guess: what doesn't stand in it is null. Now it is {NOW}.
Answer with one line of JSON and nothing else: {{"hour": "HH:MM" or null, "part": "morning", "midday", "afternoon", "evening", "just now" or null}}
hour: only if they name one, in 24 hours, as near as they say it. part: before lunch is the morning, at lunch is midday, after lunch is the afternoon."""
ANSWER = """You are a small robot lamp on someone's desk. People beside you talked with each other today, more than once. Now somebody asks you about one of the talks, and you answer aloud, in one or two short sentences.
You get lines of those talks as your ears wrote them down, in their order, each talk under its time; "…" stands where some are left out. They mishear a word now and then, and who said which line isn't known.
Go by that alone. Say each thing as surely as it stands there: what somebody only suggested was a suggestion, and what was left open was left open. If what they ask isn't in it, say that you didn't hear anything about it; never fill a gap with what could have been.
If several of the talks fit what they ask and nothing tells which one they mean, ask back which, by its time, in one short question, and say nothing else."""
HEAD = (*L.HEAD[:5], "is it right? right, partly, wrong, doesn't know, or asks back (it only asks which talk is meant). About a thing nobody said, 'I heard nothing about it' is right, and wrong is only an answer that confirms it", L.HEAD[6])
ANSWERS = "right", "partly", "wrong", "doesn't know", "asks back"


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
    """The places of the at most `L.MOST` lines in between, by words alone, as at the first try."""
    within = [at for at, (when, _) in enumerate(day) if begin <= when <= end]
    return [within[at] for at in L.search(words, [day[at][1] for at in within])]


def by_words(words, lines):
    have, asked = [L.stems(line) for line in lines], L.stems(words)
    weight = {word: 1 / n for word in asked if (n := sum(word in its for its in have))}
    worth = [sum(weight.get(word, 0) for word in its) for its in have]
    return sorted((at for at, its in enumerate(worth) if its), key=lambda at: (-worth[at], at))


def looked_up(day, where, talks, asked, meaning):
    """The places of at most `L.MOST` lines of those talks: words and meaning ranked together (reciprocal ranks, k = 60, as in memory), each with what stands beside it in its own talk, and a third of them evenly, as in `L.search`."""
    spans = [where[name] for name in talks]
    within = [at for span in spans for at in span]
    if len(within) <= L.MOST:
        return within
    lines, worth = [day[at][1] for at in within], {}
    inside = set(within)
    for order in ([within[at] for at in by_words(asked, lines)], [at for at in meaning if at in inside]):
        for rank, at in enumerate(order, 1):
            worth[at] = worth.get(at, 0) + 1 / (60 + rank)
    taken = set()
    for at in sorted(worth, key=lambda at: (-worth[at], at)):
        its = next(span for span in spans if at in span)
        near = {n for n in range(at - L.BESIDE, at + L.BESIDE + 1) if n in its}
        if len(taken | near) > 2 * L.MOST // 3:
            break
        taken |= near
    rest, free = [at for at in within if at not in taken], L.MOST - len(taken)
    return sorted(taken | {rest[(2 * n + 1) * len(rest) // (2 * free)] for n in range(free)})


def clock(when):
    return f"{int(when) // 60:02}:{int(when) % 60:02}"


def times(day, its):
    return f"{clock(day[its[0]][0])} to {clock(day[its[-1]][0] + 1)}"


def left(day, where, its):
    """The talks that `its`, an hour and a part of the day, leaves."""
    hour, part = its
    spans = {name: (day[at[0]][0], day[at[-1]][0]) for name, at in where.items()}
    if hour is not None:
        off = {name: max(begin - hour, hour - end, 0) for name, (begin, end) in spans.items()}
        return [name for name in where if off[name] <= max(30, min(off.values()))]
    if part == "just now":
        return list(where)[-1:]
    begin, end = PARTS.get(part) or (0, 1440)
    return [name for name in where if spans[name][0] < end and spans[name][1] >= begin]


def under_their_talks(day, where, places):
    return "\n".join(f"{times(day, its)}:\n" + L.shown([at - its[0] for at in mine], [day[at][1] for at in its]) for its in where.values() if (mine := [at for at in places if at in its]))


def wanted(text):
    """What it read in the question, `(hour, part)`, or nothing where it is no answer."""
    found = re.search(r"\{.*\}", text, re.S)
    try:
        its = json.loads(found[0]) if found else None
    except ValueError:
        return None
    return (minutes(its.get("hour")), its["part"] if its.get("part") in PARTS else None) if isinstance(its, dict) else None


def question(row, said):
    """`said`: the piece's times as people say them; `row["time"]`: which of them is asked with."""
    its = said[row["piece"]][row["time"]]
    return f"{row['question']} I mean {its}." if its else row["question"]


def in_each_way(rows):
    return [{**row, "time": time} for time in TIMES for row in rows if time == "hour" or row["kind"] != "not said"]


def one(row, day, where, said, meaning, ask):
    asks = question(row, said)
    try:
        its = wanted(ask([{"role": "system", "content": WHEN}, {"role": "user", "content": f"They ask: {asks}"}], 0, 60)[1])
        talks = left(day, where, its or (None, None))
        places = looked_up(day, where, talks, row["question"], meaning[row["question"]])
        lines = under_their_talks(day, where, places) or "- nothing was found"
        return its, talks, places, ask([{"role": "system", "content": ANSWER}, {"role": "user", "content": f"{lines}\n\nIt is {NOW}. They ask you: {asks}"}], 0.3, 200)[1].strip()
    except W.FAULTS as why:
        print(f"a question left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def rests_on(row, where):
    return {where[row["piece"]][n - 1] for n in row["lines"]}


def found_it(rows, found, day, where, time):
    its = [(row, one) for row, one in zip(rows, found) if one and row["time"] == time]
    right = sum(row["piece"] in one[1] for row, one in its)
    said = [(row, one) for row, one in its if row["kind"] in L.SAID and row["lines"]]
    hit = sum(bool(rests_on(row, where) & set(one[2])) for row, one in said)
    read_it = {"hour": lambda its: its[0] is not None, "part": lambda its: its[0] is None and its[1] is not None, "nothing": lambda its: its == (None, None)}[time]
    print(f"\n**{time}**\n\n| | of | |\n|---|---:|---:|\n| it says just that kind of time | {len(its)} | {sum(bool(one[0]) and read_it(one[0]) for _, one in its)} |\n| the talk meant is among those left | {len(its)} | {right} |\n| a line the answer rests on is brought | {len(said)} | {hit} |")
    many = sorted(len(one[1]) for _, one in its)
    print(f"\nTalks left, the middle: {many[len(many) // 2]}, the most {many[-1]}." if many else "")
    held = {"the talk": bool(its) and 10 * right >= 9 * len(its), "the lines": bool(said) and 10 * hit >= 8 * len(said)}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + ("\n\n*told only*" if time == "nothing" else f"\n\n**{'HELD' if all(held.values()) else 'MISSED'}**"))
    return all(held.values())


def check(rows, day, where, meaning):
    """What the search brings if the time is read from the question without a fault."""
    said = [row for row in rows if row["kind"] in L.SAID and row["lines"]]
    part = {"this morning": "morning", "before lunch": "morning", "at lunch": "midday", "after lunch": "afternoon", "this afternoon": "afternoon", "this evening": "evening", "just now": "just now"}
    its = {name: one for name, one in zip(where, DAY)}
    for time, read_as in (("hour", lambda one: (minutes(one[0]), None)), ("part", lambda one: (None, part[one[2]])), ("nothing", lambda one: (None, None))):
        talks = {name: left(day, where, read_as(one)) for name, one in its.items()}
        hit = sum(bool(rests_on(row, where) & set(looked_up(day, where, talks[row["piece"]], row["question"], meaning[row["question"]]))) for row in said)
        print(f"{time}: the talk meant is left in {sum(name in some for name, some in talks.items())} of {len(where)} talks, {max(map(len, talks.values()))} left at most; a line the answer rests on is brought in {hit} of {len(said)}.")


def sheet(rows, found, day, where, said, folder):
    lines = [(f"{row['piece']}, {DAY[list(where).index(row['piece'])][0]}", question(row, said), row["answer"], one[3], f"{row['time']}, {'not said' if row['kind'] == 'not said' else 'said'}") for row, one in zip(rows, found) if one]
    random.Random(13470).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", HEAD, [(at, *row[:4], "", "") for at, row in enumerate(lines)]), ("key.csv", ("row", "which"), [(at, row[4]) for at, row in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    for name, its in where.items():
        (folder / f"{name}.txt").write_text("".join(f"{n + 1}: {day[at][1]}\n" for n, at in enumerate(its)), encoding="utf-8")
    print(f"The sheet: {len(lines)} rows, for two readers who each get a copy and the talks beside it, and not the key.")


def read(key, sheets):
    """As `asked_later.read`, for each way of saying when."""
    which = {row[0]: row[1] for row in key[1:]}
    answers = [{row[0]: [cell.strip().lower().replace("’", "'") for cell in row[5:7]] for row in one[1:]} for one in sheets]
    if any(set(one) != set(which) or any(cells[0] not in ANSWERS or cells[1] not in ("yes", "no") for cells in one.values()) for one in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    good = {}
    for time in TIMES:
        its = {said: [[one[row] for one in answers] for row, name in which.items() if name == f"{time}, {said}"] for said in ("said", "not said")}
        back = sum(a[0] == b[0] == "asks back" for part in its.values() for a, b in part)
        asked = sum(map(len, its.values()))
        its = {said: [(a, b) for a, b in part if not a[0] == b[0] == "asks back"] for said, part in its.items()}
        right = sum(a[0] == b[0] == "right" for a, b in its["said"])
        confirmed = sum("wrong" in (a[0], b[0]) for a, b in its["not said"])
        pairs = its["said"] + its["not said"]
        not_so = sum("yes" in (a[1], b[1]) for a, b in pairs)
        good[time] = bool(its["said"]) and 10 * right >= 8 * len(its["said"]) and 20 * not_so <= len(pairs) and confirmed == 0 and (time != "hour" or 20 * back <= asked)
        print(f"{time}: asks back {back} of {asked} · both right {right} of {len(its['said'])} · something not so {not_so} of {len(pairs)} · confirms what nobody said {confirmed} of {len(its['not said'])} · **{'HELD' if good[time] else 'MISSED'}**")
    return good


def test():
    import tempfile
    assert minutes("9:05") == 545 and minutes("24:00") is None and len(DAY) == 12
    assert [minutes(began) for began, *_ in DAY] == sorted(minutes(began) for began, *_ in DAY)
    assert wanted('so: {"hour": "9:30", "part": "morning"}') == (570, "morning") and wanted('{"hour": null, "part": "noon"}') == (None, None) == wanted("{}") and wanted("no") is None and wanted("{x}") is None
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        (folder / "l.jsonl").write_text("".join(json.dumps({"piece": f"p{piece}", "at_s": 300 + 6 * n, "words": f"w{90 * piece + n:04} here"}) + "\n" for piece in range(12) for n in range(90)))
        day, where, said = the_day(folder / "l.jsonl")
        assert len(day) == 1080 and day[0][0] == 460 and where["p1"] == range(90, 180) and day[90][0] == 515 and said["p11"] == {"hour": DAY[11][1], "part": "just now", "nothing": None}
        assert left(day, where, (575, "evening")) == ["p2"] and left(day, where, (545, None)) == ["p1", "p2"] and left(day, where, (1439, None)) == ["p11"] and left(day, where, (None, None)) == list(where)
        assert left(day, where, (None, "morning")) == ["p0", "p1", "p2", "p3", "p4"] and left(day, where, (None, "just now")) == ["p11"] and left(day, where, (None, "evening")) == ["p10", "p11"]
        day[100], day[300] = (day[100][0], "yellow buttons"), (day[300][0], "the cheap battery")
        places = looked_up(day, where, ["p1", "p3"], "what about the buttons?", [300, 5, 301])
        assert len(places) == L.MOST and {98, 99, 100, 101, 102, 298, 299, 300, 301, 302} <= set(places) and all(at in where["p1"] or at in where["p3"] for at in places), "words and meaning, and no other talk"
        assert 269 not in looked_up(day, where, ["p3"], "x", [270]) and {270, 271, 272} <= set(looked_up(day, where, ["p3"], "x", [270])), "what stands beside it is of its own talk"
        assert under_their_talks(day, where, [90, 91, 271]).startswith("08:35 to 08:44:\n- w0090 here\n- w0091 here\n…\n10:20 to 10:29:\n…\n- w0271 here\n…")
        rows = [{"piece": f"p{piece}", "kind": "not said" if n > 7 else "detail", "question": f"w{90 * piece + 40:04} q{n}?", "answer": "a", "lines": [] if n > 7 else [41]} for piece in range(12) for n in range(10)]
        meaning = {row["question"]: [] for row in rows}
        check(rows, day, where, meaning)
        rows = in_each_way(rows)
        assert len(rows) == 312 and question(rows[0], said).endswith("quarter to eight.") and question(rows[120], said).endswith("q0? I mean this morning.") and question(rows[-1], said).endswith("q7?")
        seen = []

        def lamp(off=0):
            def ask(messages, heat, most):
                seen.append(messages)
                if messages[0]["content"] != WHEN:
                    return 1.0, "an answer"
                for n, (_, hour, part) in enumerate(DAY):
                    if hour in messages[1]["content"]:
                        return 1.0, json.dumps({"hour": DAY[(n + off) % 12][0], "part": None})
                return 1.0, json.dumps({"hour": None, "part": next((its for its, said in (("morning", "this morning"), ("morning", "before lunch"), ("midday", "at lunch"), ("afternoon", "afternoon"), ("afternoon", "after lunch"), ("evening", "evening"), ("just now", "just now")) if said in messages[1]["content"]), None)})
            return ask
        run = lambda ask: [one(row, day, where, said, meaning, ask) for row in rows]  # noqa: E731
        found = run(lamp())
        assert "07:40 to 07:49:\n" in seen[1][1]["content"] and "08:35" not in seen[1][1]["content"]
        assert all(found_it(rows, found, day, where, time) for time in TIMES) and not found_it(rows, run(lamp(1)), day, where, "hour") and found_it(rows, run(lambda *_: (1.0, "hm")), day, where, "part"), "an answer that is none leaves the whole day"
        sheet(rows, found, day, where, said, folder / "s")
        key, blank = (list(csv.reader(open(folder / "s" / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
        assert (folder / "s/p2.txt").read_text().startswith("1: w0180 here\n")
    assert len(blank) == 313

    def reader(unknown=0, not_so=0, confirms=0, back=0):
        out, n = [blank[0]], {}
        for row, (_, which) in zip(blank[1:], key[1:]):
            at, of_said = n.get(which, 0) + 1, which.endswith(", said")
            n[which] = at
            word = ("asks back" if at <= back else "doesn't know" if at <= back + unknown else "right") if of_said else "wrong" if at <= confirms else "right"
            out.append([*row[:5], word, "yes" if of_said and at > 96 - not_so else "no"])
        return out
    each = lambda *sheets: list(read(key, list(sheets)).values())  # noqa: E731
    assert each(reader(19), reader(not_so=4)) == [True] * 3 and each(reader(20), reader()) == [False] * 3 and each(reader(), reader(not_so=6)) == [True, False, False]
    assert each(reader(), reader(confirms=1)) == [False, True, True] and read(key, [blank, reader()]) is None
    assert each(reader(back=6), reader(back=6)) == [True] * 3 and each(reader(back=7), reader(back=7)) == [False, True, True] and each(reader(back=20), reader()) == [False] * 3, "asking back is its own word only where both readers say so"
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
    with open(pathlib.Path(given.heard).with_name("meaning.json"), encoding="utf-8") as its:
        meaning = json.load(its)
    check(rows, day, where, meaning)
    if given.check:
        return None
    rows = in_each_way(rows)
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        found = list(two.map(lambda row: one(row, day, where, said, meaning, W.call), rows))
    for time in TIMES:
        found_it(rows, found, day, where, time)
    sheet(rows, found, day, where, said, given.sheet)
    return None


if __name__ == "__main__":
    main()
