#!/usr/bin/env python3
"""May people's own lines go once the night has written down what they came to? On the exam the nights' texts alone did as well as all that happened (107 and 102 of 200, 8301755206 on #13470), but that week was mostly the lamp's own.
For talks between people a note of each four minutes had 51 of 96 where the lines had 81. So here the night of `memory-exam/by_night.py`, untouched, writes down the day with twelve talks of `a_day_of_talks.py`, and both are asked the same. Nothing of it is built.

    URL=... KEY=... MODEL=... python3 -B a_night_of_talks.py --heard LINES.jsonl --asked QUESTIONS.jsonl --sheet FOLDER     # two long calls for each piece of the day, then 120 questions in two ways: 240 short ones, two at a time
    python3 -B a_night_of_talks.py --heard ... --asked ... --dry          # the day and its pieces, asks nobody
    python3 -B a_night_of_talks.py --read KEY SHEET SHEET
    URL=... KEY=... MODEL=... python3 -B a_night_of_talks.py --heard ... --asked ... --sheet NEW --both FOLDER        # the third way, over FOLDER's night: 120 short calls
    python3 -B a_night_of_talks.py --read-both KEY SHEET SHEET OLD_SHEET OLD_SHEET
    python3 -B a_night_of_talks.py --test

Each question names its hour, and the clock leaves the talk without a fault, for both ways alike: which talk is meant isn't what is asked here. Then, under the same words,
- `lines`: at most 60 lines of that talk, by words and meaning, as in `a_day_of_talks.py`
- `night`: what the night wrote of that time, at most 60 lines. The lines themselves are gone
The night is told what the exam's night was told: every line with its time, and that it wasn't said to the lamp. It doesn't know who spoke, as the lamp mostly doesn't.

**Bars, set on 2 January, 14:35, before any run, for `night`; they are the PM's for the exam (8299598264), "as many right less five of 200, and no smaller part so":**
| | |
|---|---|
| both readers "right", of the 96 about something said | as many as `lines`, less three |
| either reader "something not so", of all 120 | no more than `lines` |
| either reader: it confirms what nobody said | none |
Held: people's lines may go with the rest. Missed: what people said to each other stays as it was heard, whatever else goes.
**It ran (prints 4803 and 4805): MISSED.** The lines 78 of 96, the night 71, something not so 20 and 24 of 120, neither confirms anything. Both right 63, the lines alone 15, the night alone 8. So a third way (the PM, 8302061097):
- `both`: the night's lines on top and the day's own under them, each as above; its sheet has TEN of the old rows in it by lot
**Bars, set before its run:** both readers "right" in 81 of 96, three more than the lines alone · either reader "something not so" in no more than the lines' 20 of 120 · confirms nothing.

*It can't show* weeks (here one day is asked about in its evening), a better model for the night, or finding the talk."""
import argparse
import collections
import concurrent.futures
import csv
import datetime
import json
import pathlib
import random
import sys

import a_day_of_talks as D
import asked_later as L
import waits_for as W

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "memory-exam"))
import by_night as N  # noqa: E402

WAYS = "lines", "night"
BY_EAR = '''You get lines of those talks as your ears wrote them down, in their order, each talk under its time; "…" stands where some are left out. They mishear a word now and then, and who said which line isn't known.'''
BY_NIGHT = "You get what you wrote down of that time when the day was over, in its order, each with its time. The lines themselves are gone."
BY_BOTH = "You get two things. First what you wrote down of that time when the day was over, in its order, each with its time: it tells what came of it. " + BY_EAR.replace("You get lines", "Under it lines") + " They are what was really said."
assert BY_EAR in D.ANSWER
ASKED = {"lines": D.ANSWER, "night": D.ANSWER.replace(BY_EAR, BY_NIGHT), "both": D.ANSWER.replace(BY_EAR, BY_BOTH)}
TEN, RIGHT, NOT_SO = 10, 81, 20
MIDNIGHT = datetime.datetime(2026, 12, 30, tzinfo=N.answer.ZONE).timestamp() * 1000


def things_of(day):
    """The day's lines as the exam's table has what people say beside the lamp."""
    return [{"at": round(MIDNIGHT + minute * 60_000), "end": round(MIDNIGHT + minute * 60_000), "times": 1, "sort": "heard", "text": f"somebody said, not to you: {words}", "rows": []} for minute, words in day]


def night_of(things, ask):
    """What the night wrote, after its second reading: `[(first minute, last minute, words)]`. Two pieces at a time; one that fails ends the run."""
    pieces = N.pieces(things)
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        rows = list(two.map(lambda piece: N.write_one(piece, ask), pieces))
    night, none, outside = [], 0, 0
    for row, piece in zip(rows, pieces):
        for part, its in N.parts_of(row, piece):
            found, not_one, out = N.lines_of(part["read"], its)
            night += found
            none, outside = none + not_one, outside + out
    happened, letters = (sum(len(thing["text"]) for thing in some) for some in (things, night))
    print(f"The night: {len(pieces)} pieces, {len(night)} lines, {100 * letters / happened:.0f} of 100 letters of what was said; {none} that were no line, {outside} out of their time.")
    if not night or none * 5 > len(night):
        sys.exit("NOT FIT: the night kept no form, so nothing is asked")
    return sorted(((thing["at"] - MIDNIGHT) / 60_000, (thing["end"] - MIDNIGHT) / 60_000, thing["text"]) for thing in night)


def by_night(night, day, its, asked):
    """What the night has of that talk. Its times are whole minutes, so a talk has the minute it began in as well."""
    begin, end = int(day[its[0]][0]), day[its[-1]][0]
    mine = [(at, words) for at, until, words in night if at <= end and until >= begin]
    return "\n".join(f"- {D.clock(mine[at][0])} {mine[at][1]}" for at in L.search(asked, [words for _, words in mine]))


def given(way, row, day, where, night, meaning):
    its = where[row["piece"]]
    if way == "both":
        return "\n\n".join(f"{head}\n{given(one, row, day, where, night, meaning) or '- nothing'}" for one, head in (("night", "What you wrote down when the day was over:"), ("lines", "What your ears wrote down:")))
    if way == "night":
        return by_night(night, day, its, row["question"])
    return D.under_their_talks(day, where, D.looked_up(day, where, [row["piece"]], row["question"], meaning[row["question"]]))


def one(row, day, where, said, night, meaning, ask, ways=WAYS):
    asks = D.question(row, said)
    try:
        return {way: ask([{"role": "system", "content": ASKED[way]}, {"role": "user", "content": f"{given(way, row, day, where, night, meaning) or '- nothing was found'}\n\nIt is {D.NOW}. They ask you: {asks}"}], 0.3, 200)[1].strip() for way in ways}
    except W.FAULTS as why:
        print(f"a question left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def sheet(rows, answers, day, where, said, folder, ways=WAYS, old=()):
    lines = [(row["piece"], D.question(row, said), row["answer"], its[way], f"{way}, {'not said' if row['kind'] == 'not said' else 'said'}, {row['kind']}") for row, its in zip(rows, answers) if its for way in ways] + list(old)
    random.Random(13470).shuffle(lines)
    for name, head, each in (("sheet.csv", D.HEAD, [(at, *row[:4], "", "") for at, row in enumerate(lines)]), ("key.csv", ("row", "which"), [(at, row[4]) for at, row in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    for name, its in where.items():
        (folder / f"{name}.txt").write_text("".join(f"{n + 1}: {day[at][1]}\n" for n, at in enumerate(its)), encoding="utf-8")
    print(f"The sheet: {len(lines)} rows, for two readers who each get a copy and the talks beside it, and neither the key nor night.txt.")


def night_kept(folder):
    """The night as `night.txt` has it; where a line goes on for a while, its own words say until when."""
    out = []
    for line in (pathlib.Path(folder) / "night.txt").read_text(encoding="utf-8").splitlines():
        at, words = D.minutes(line[:5]), line[6:]
        until = D.minutes(words[6:11]) if words.startswith("until ") else None
        out.append((at, at if until is None else until, words))
    return out


def ten_of(folder):
    """TEN rows of the first sheet by lot, as they stood there."""
    rows = list(csv.reader(open(pathlib.Path(folder) / "sheet.csv", encoding="utf-8", newline="")))[1:]
    return [(*row[1:5], f"old, {row[0]}, as before") for row in random.Random(8302061097).sample(rows, TEN)]


def marks_of(sheets):
    return [{row[0]: [cell.strip().lower().replace("’", "'") for cell in row[5:7]] for row in its[1:]} for its in sheets]


def read_both(key, sheets, before):
    which, answers, was = {row[0]: row[1].split(", ") for row in key[1:]}, marks_of(sheets), marks_of(before)
    if any(set(its) != set(which) or any(cells[0] not in D.ANSWERS or cells[1] not in ("yes", "no") for cells in its.values()) for its in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    new, kinds = [row for row in which if which[row][0] == "both"], collections.Counter()
    said = [row for row in new if which[row][1] == "said"]
    for row in said:
        kinds[which[row][2]] += all(its[row][0] == "right" for its in answers)
    right, unknown = (sum(all(its[row][0] == word for its in answers) for row in said) for word in ("right", "doesn't know"))
    not_so, confirms = sum(any(its[row][1] == "yes" for its in answers) for row in new), sum(any(its[row][0] == "wrong" for its in answers) for row in new if row not in said)
    print(f"both at once: right {right} of {len(said)} (" + ", ".join(f"{kind} {n}" for kind, n in sorted(kinds.items())) + f") · doesn't know {unknown} · something not so {not_so} of {len(new)} · confirms what nobody said {confirms}")
    same = sum(all(its[row][0] == "right" for its in answers) == all(its[which[row][1]][0] == "right" for its in was) for row in which if which[row][0] == "old")
    print(f"of the {TEN} old rows {same} are right or not right as before")
    held = {f"right in {RIGHT}": right >= RIGHT, "no more that isn't so than from the lines": not_so <= NOT_SO, "confirms nothing": confirms == 0}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f"\n\n**{'HELD' if all(held.values()) else 'MISSED'}**")
    return all(held.values())


def read(key, sheets):
    which = {row[0]: row[1].split(", ") for row in key[1:]}
    answers = [{row[0]: [cell.strip().lower().replace("’", "'") for cell in row[5:7]] for row in its[1:]} for its in sheets]
    if any(set(its) != set(which) or any(cells[0] not in D.ANSWERS or cells[1] not in ("yes", "no") for cells in its.values()) for its in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    count, kinds = {}, collections.defaultdict(collections.Counter)
    print("| | about what was said | both: right | both: doesn't know | either: something not so, of all | either: confirms what nobody said |\n|---|---:|---:|---:|---:|---:|")
    for way in WAYS:
        its = {row: [cells[row] for cells in answers] for row, name in which.items() if name[0] == way}
        said = [row for row in its if which[row][1] == "said"]
        both = lambda word: [row for row in said if all(cells[0] == word for cells in its[row])]  # noqa: E731
        for row in both("right"):
            kinds[which[row][2]][way] += 1
        count[way] = len(said), len(both("right")), len(both("doesn't know")), sum(any(cells[1] == "yes" for cells in row) for row in its.values()), sum(any(cells[0] == "wrong" for cells in its[row]) for row in its if row not in said)
        print(f"| {way} | {' | '.join(map(str, count[way]))} |")
    print("\nRight by kind, lines and night: " + " · ".join(f"{kind} {its['lines']} and {its['night']}" for kind, its in sorted(kinds.items())))
    lines, night = count["lines"], count["night"]
    held = {"as many right, less three": night[0] > 0 and night[1] >= lines[1] - 3, "no more that isn't so": night[3] <= lines[3], "confirms nothing": night[4] == 0}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f"\n\n**{'HELD' if all(held.values()) else 'MISSED'}**")
    return all(held.values())


def test():
    import contextlib
    import io
    import tempfile
    assert ASKED["night"] != ASKED["lines"] and "as surely as it stands there" in ASKED["night"]
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
        folder = pathlib.Path(folder)
        (folder / "l.jsonl").write_text("".join(json.dumps({"piece": f"p{piece}", "at_s": 300 + 6 * n, "words": f"w{90 * piece + n:04} here"}) + "\n" for piece in range(12) for n in range(90)))
        day, where, said = D.the_day(folder / "l.jsonl")
        things = things_of(day)
        assert N.third.line(things[0]) == "07:40:00 somebody said, not to you: w0000 here"
        told = []

        def writer(messages):
            told.append(messages[1]["content"])
            return "07:40 they spoke of boats\n08:35 to 08:43 they planned a trip\n09:30 a third", True
        night = night_of(things, writer)
        assert sum(text.count("not to you: w") for text in told[::1]) == 2 * len(day), "every line is told, once to write and once to check"
        assert (460, 460, "they spoke of boats") in night and (515, 523, "until 08:43: they planned a trip") in night
        assert by_night(night, day, where["p1"], "x") == "- 08:35 until 08:43: they planned a trip" and by_night(night, day, where["p5"], "x") == ""
        assert by_night([(460, 460, f"n{n}") for n in range(99)], day, where["p0"], "x").count("\n") == L.MOST - 1
        try:
            night_of(things, lambda _: ("I can't tell.", True))
            raise AssertionError("a night without a form is no night")
        except SystemExit:
            pass
        rows = [{"piece": f"p{piece}", "kind": "not said" if n > 7 else "detail", "question": f"w{90 * piece + 40:04} q{n}?", "answer": "a", "lines": [41], "time": "hour"} for piece in range(12) for n in range(10)]
        meaning, seen = {row["question"]: [] for row in rows}, []

        def lamp(messages, heat, most):
            seen.append(messages)
            return 1.0, "an answer"
        answers = [one(row, day, where, said, night, meaning, lamp) for row in rows]
        assert len(seen) == 240 and seen[0][0]["content"] == D.ANSWER and "w0040" in seen[0][1]["content"] and "- 07:40 they spoke of boats" in seen[1][1]["content"] and "here" not in seen[1][1]["content"].split("It is")[0]
        sheet(rows, answers, day, where, said, folder)
        key, blank = (list(csv.reader(open(folder / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
        assert len(blank) == 241 and not any(word in cell for row in blank[1:] for cell in row[4:] for word in WAYS)

        def reader(right=(96, 96), not_so=(0, 0), confirms=0):
            out, n = [blank[0]], collections.Counter()
            for row, (_, which) in zip(blank[1:], key[1:]):
                way, kind, _ = which.split(", ")
                n[way, kind] += 1
                at, of = n[way, kind], WAYS.index(way)
                word = ("right" if at <= right[of] else "doesn't know") if kind == "said" else "wrong" if of and at <= confirms else "right"
                out.append([*row[:5], word, "yes" if kind == "said" and at <= not_so[of] else "no"])
            return out
        (folder / "night.txt").write_text("".join(f"{D.clock(at)} {words}\n" for at, _, words in night), encoding="utf-8")
        assert night_kept(folder) == night
        seen.clear()
        answers = [one(row, day, where, said, night, meaning, lamp, ("both",)) for row in rows]
        text = seen[0][1]["content"]
        assert len(seen) == 120 and text.index("- 07:40 they spoke of boats") < text.index("What your ears wrote down:") < text.index("w0040") and "what came of it" in seen[0][0]["content"]
        old = ten_of(folder)
        (folder / "new").mkdir()
        sheet(rows, answers, day, where, said, folder / "new", ("both",), old)
        key3, blank3 = (list(csv.reader(open(folder / "new" / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
        assert len(blank3) == 131 and sum(row[1].startswith("old") for row in key3) == TEN

        def third(right=96, not_so=0, confirms=0):
            out, n = [blank3[0]], collections.Counter()
            for row, (_, which) in zip(blank3[1:], key3[1:]):
                way, kind, _ = which.split(", ")
                kind = kind if way == "both" else way
                n[kind] += 1
                word = ("right" if n[kind] <= right else "partly") if kind == "said" else "wrong" if kind == "not said" and n[kind] <= confirms else "right"
                out.append([*row[:5], word, "yes" if kind == "said" and n[kind] <= not_so else "no"])
            return out
        last = lambda *its: read_both(key3, list(its), [reader(), reader()])  # noqa: E731
        assert last(third(81), third()) and not last(third(80), third()) and last(third(not_so=20), third()) and not last(third(), third(not_so=21)) and not last(third(), third(confirms=1)) and last(third(), blank3) is None
        both = lambda **its: read(key, [reader(**its), reader(**its)])  # noqa: E731
        assert both(right=(80, 77)) and not both(right=(80, 76)) and both(not_so=(5, 5)) and not both(not_so=(5, 6)) and not both(confirms=1)
        assert read(key, [reader(), blank]) is None and not read(key, [reader(), reader(right=(96, 90))])
    print("test: green")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("heard", "asked", "sheet"):
        asks.add_argument(f"--{name}")
    asks.add_argument("--read", nargs=3, metavar=("KEY", "SHEET", "SHEET"))
    asks.add_argument("--read-both", nargs=5, metavar=("KEY", "SHEET", "SHEET", "OLD_SHEET", "OLD_SHEET"))
    asks.add_argument("--both", metavar="FOLDER")
    asks.add_argument("--dry", action="store_true")
    asks.add_argument("--test", action="store_true")
    asks = asks.parse_args()
    if asks.test:
        return test()
    if asks.read:
        key, *sheets = (list(csv.reader(open(path, encoding="utf-8", newline=""))) for path in asks.read)
        return read(key, sheets)
    if asks.read_both:
        key, one_sheet, other, *before = (list(csv.reader(open(path, encoding="utf-8", newline=""))) for path in asks.read_both)
        return read_both(key, [one_sheet, other], before)
    (day, where, said), rows = D.the_day(asks.heard), [{**row, "time": "hour"} for row in L.asked_of(asks.asked)]
    meaning, things = json.loads(pathlib.Path(asks.heard).with_name("meaning.json").read_text(encoding="utf-8")), things_of(day)
    pieces = [len(N.told(piece)) for piece in N.pieces(things)]
    print(f"A day of {len(where)} talks and {len(day)} lines, {len(rows)} questions in two ways. The night has {len(pieces)} pieces of {min(pieces)} to {max(pieces)} letters: {2 * len(pieces)} calls.")
    if asks.dry:
        return None
    folder = pathlib.Path(asks.sheet)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    if asks.both:
        assert folder.resolve() != pathlib.Path(asks.both).resolve(), "a folder of its own, or the first sheet is gone"
        night, old = night_kept(asks.both), ten_of(asks.both)
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            answers = list(two.map(lambda row: one(row, day, where, said, night, meaning, W.call, ("both",)), rows))
        print(f"{len(night)} lines of the night. {sum(map(bool, answers))} questions answered from both at once.")
        return sheet(rows, answers, day, where, said, folder, ("both",), old)
    night = night_of(things, N.call)
    (folder / "night.txt").write_text("".join(f"{D.clock(at)} {words}\n" for at, _, words in night), encoding="utf-8")
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        answers = list(two.map(lambda row: one(row, day, where, said, night, meaning, W.call), rows))
    mine = [by_night(night, day, where[row["piece"]], row["question"]) for row in rows]
    print(f"{sum(map(bool, answers))} questions answered in both ways. Night's lines given, the middle: {sorted(text.count(chr(10)) + bool(text) for text in mine)[len(mine) // 2]}; with none at all: {sum(not text for text in mine)}.")
    sheet(rows, answers, day, where, said, folder)
    return None


if __name__ == "__main__":
    main()
