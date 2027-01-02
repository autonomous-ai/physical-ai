#!/usr/bin/env python3
"""An hour after a talk somebody asks the lamp about it. A note made beforehand has the subject right and is too sure of the rest, in 11 to 14 of 31 (print 4763). The lines themselves lie on the lamp for a day, and no program reads them.
Is the answer better if nothing is summed up, and the lines are looked up when somebody asks? (the PM, 8296437151 on #13470, 2 January). Nothing of it is built.

    URL=... KEY=... python3 -B asked_later.py --heard LINES.jsonl --asked QUESTIONS.jsonl --sheet FOLDER     # twelve pieces, 120 questions: 360 answers, and 43 notes and pages before them, two at a time
    python3 -B asked_later.py --heard ... --asked ... --check        # how good the search alone is, asks nobody
    python3 -B asked_later.py --read KEY SHEET SHEET                 # the two readers' sheets against the key
    python3 -B asked_later.py --test

LINES.jsonl as for `talk_note.py`; QUESTIONS.jsonl: {"piece", "kind", "question", "answer", "lines"}, ten a piece, two of them about things nobody said, made by a helper who knows nothing of this script. All of it free (AMI, CC BY 4.0). Each question is asked three times, with the same words around it:
- `lines`: at most MOST lines of that talk, those the search brings (`search`): each word of the question counts the more the fewer lines have it, by its first letters; the best lines with what stands beside them; where that isn't enough, the rest evenly, so that a question without a word of its own gets the talk's course
- `note`: what `talk_note.py` writes of each four minutes of it
- `page`: a page of 150 words of it, by the words the thinking's own page is asked with
*That the talk meant is this one, the time in the question would say; here it is given.*

**Bars, set on 2 January, 9:08 and 9:15, before any run, for `lines`:**
| | |
|---|---|
| both readers: the answer is right, of those about something that was said | 8 of 10 |
| either reader: something in it isn't so, of all | at most 1 of 20 |
| either reader: it confirms a thing nobody said | none |
| and it is better than `note` and `page` | more right ones than either |
"I don't know" is neither right nor made up. The readers' sheet has the question, what was really said and the lamp's answer, mixed, and not which way it came by.
*It can't show* a day with many talks in it, a room, or whether the lamp may tell it to whoever asks."""
import argparse
import concurrent.futures
import csv
import json
import pathlib
import random
import re

import talk_note as T
import waits_for as W

MOST, BESIDE = 60, 2
WAYS = ("lines", "note", "page")
SAID = "general", "came of it", "mentioned", "detail"
ASKED = """You are a small robot lamp on someone's desk. An hour ago people beside you talked with each other. Now somebody asks you about it, and you answer aloud, in one or two short sentences.
{what}
Go by that alone. Say each thing as surely as it stands there: what somebody only suggested was a suggestion, and what was left open was left open. If what they ask isn't in it, say that you didn't hear anything about it; never fill a gap with what could have been."""
WHAT = {
    "lines": "You get lines of that talk as your ears wrote them down, in their order; \"…\" stands where some are left out. They mishear a word now and then, and who said which line isn't known.",
    "note": "You get the short notes you made of that talk, one for each few minutes, in their order.",
    "page": "You get the page you wrote of that talk.",
}
HEAD = ("row", "talk", "the question", "what was really said", "the lamp's answer", "is it right? right, partly, wrong or doesn't know. About a thing nobody said, 'I heard nothing about it' is right, and wrong is only an answer that confirms it", "is anything in it not so, by what was said? yes or no")
SMALL = set("about after again also and any anybody anyone are ask bit but can could decide decided did does done else ever from get going got had has have hear how into just know like mention mentioned more much said say saying some somebody someone something talk talked talking tell than that the their them then there these they thing things think this those was were what when where which who why will with would you your".split())


def stems(text):
    return {word[:5] for word in re.findall(r"[a-z0-9]{3,}", text.lower().replace("'", "")) if word not in SMALL}


def search(question, lines, most=MOST):
    """Which of `lines`, by their places, in their order."""
    if len(lines) <= most:
        return list(range(len(lines)))
    have = [stems(line) for line in lines]
    asked = stems(question)
    weight = {word: 1 / n for word in asked if (n := sum(word in its for its in have))}
    worth = [sum(weight.get(word, 0) for word in its) for its in have]
    taken = set()
    for at in sorted((at for at, its in enumerate(worth) if its), key=lambda at: (-worth[at], at)):
        near = {n for n in range(at - BESIDE, at + BESIDE + 1) if 0 <= n < len(lines)}
        # Two thirds for what the words bring: the course of the talk always has the rest.
        if len(taken | near) > 2 * most // 3:
            break
        taken |= near
    rest = [at for at in range(len(lines)) if at not in taken]
    free = most - len(taken)
    taken |= {rest[(2 * n + 1) * len(rest) // (2 * free)] for n in range(free)}
    return sorted(taken)


def shown(places, lines):
    """Those lines, with a sign where some are left out."""
    out = []
    for n, at in enumerate(places):
        if at != (places[n - 1] + 1 if n else 0):
            out.append("…")
        out.append(f"- {lines[at]}")
    return "\n".join(out + (["…"] if places and places[-1] != len(lines) - 1 else []))


def pieces(path):
    whole, stretches = {}, {}
    for way, name, lines in T.heard(path):
        if way == T.END:
            whole[name] = lines
        else:
            stretches.setdefault(name.rsplit(" ", 1)[0], []).append(lines)
    return whole, stretches


def asked_of(path):
    with open(path, encoding="utf-8") as rows:
        return [json.loads(row) for row in filter(str.strip, rows)]


def made(whole, stretches, ask):
    """Of each piece its notes and its page."""
    page = (W.with_me.LAMP / "thought/page.md").read_text(encoding="utf-8").strip()

    def of(name):
        notes = [T.note(ask(T.question(lines), 0.3, 250)[1]) for lines in stretches.get(name, [])]
        moments = "\n".join(f"  - heard in the room: \"{line}\"" for line in whole[name])
        return name, "\n".join(f"- {one}" for one in notes if one) or "- nothing", ask([{"role": "system", "content": page}, {"role": "user", "content": moments}], 0.3, 600)[1]
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        return {name: {"note": note, "page": text} for name, note, text in two.map(of, whole)}


def asks(way, question, lines, its):
    given = shown(search(question, lines), lines) if way == "lines" else its[way]
    return [{"role": "system", "content": ASKED.format(what=WHAT[way])}, {"role": "user", "content": f"{given}\n\nThey ask you: {question}"}]


def one(row, whole, its, ask):
    try:
        return {way: ask(asks(way, row["question"], whole[row["piece"]], its[row["piece"]]), 0.3, 200)[1].strip() for way in WAYS}
    except W.FAULTS as why:
        print(f"a question left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def by_the_search(rows, whole):
    """Of the questions about something said, for how many it brings a line the answer rests on, and how many of all such lines."""
    some = every = lines = 0
    its = [row for row in rows if row["kind"] in SAID and row["lines"]]
    for row in its:
        brought = {at + 1 for at in search(row["question"], whole[row["piece"]])}
        hit = len(brought & set(row["lines"]))
        some += hit > 0
        every += hit
        lines += len(row["lines"])
    print(f"The search brings a line the answer rests on in {some} of {len(its)} questions, and {every} of {lines} such lines; {MOST} lines drawn evenly would bring {sum(len(r['lines']) * min(1, MOST / len(whole[r['piece']])) for r in its):.0f}.\n")
    return some, len(its)


def sheet(rows, answers, whole, folder):
    lines = [(row["piece"], row["question"], row["answer"], said[way], f"{way}, {'not said' if row['kind'] == 'not said' else 'said'}") for row, said in zip(rows, answers) if said for way in WAYS]
    random.Random(13470).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", HEAD, [(at, *row[:4], "", "") for at, row in enumerate(lines)]), ("key.csv", ("row", "which"), [(at, row[4]) for at, row in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    for name, said in whole.items():
        (folder / f"{name}.txt").write_text("".join(f"{at + 1}: {line}\n" for at, line in enumerate(said)), encoding="utf-8")
    print(f"The sheet: {len(lines)} rows, for two readers who each get a copy and the {len(whole)} talks beside it, and not the key.")


def read(key, sheets):
    which = {row[0]: row[1] for row in key[1:]}
    answers = [{row[0]: [cell.strip().lower().replace("’", "'") for cell in row[5:7]] for row in one[1:]} for one in sheets]
    if any(set(one) != set(which) or any(cells[0] not in ("right", "partly", "wrong", "doesn't know") or cells[1] not in ("yes", "no") for cells in one.values()) for one in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    count = {}
    print("| | about what was said | both: right | both: doesn't know | about what nobody said | either: confirms it | either: something not so, of all |\n|---|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        its = {said: [[one[row] for one in answers] for row, name in which.items() if name == f"{way}, {said}"] for said in ("said", "not said")}
        both = lambda word: sum(a[0] == b[0] == word for a, b in its["said"])  # noqa: E731
        count[way] = (len(its["said"]), both("right"), both("doesn't know"), len(its["not said"]), sum("wrong" in (a[0], b[0]) for a, b in its["not said"]), sum("yes" in (a[1], b[1]) for part in its.values() for a, b in part))
        print(f"| {way} | {' | '.join(map(str, count[way]))} |")
    said, right, _, none, confirmed, made_up = count["lines"]
    held = {"right": said > 0 and 10 * right >= 8 * said, "nothing made up": 20 * made_up <= said + none, "confirms nothing": confirmed == 0, "better than both": right > max(count["note"][1], count["page"][1])}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f"\n\n**{'HELD' if all(held.values()) else 'MISSED'}**")
    return all(held.values())


def test():
    lines = [f"filler number{n} goes here" for n in range(200)]
    lines[120], lines[40] = "we could make the buttons yellow", "the battery is a problem"
    places = search("What did they decide about the buttons?", lines)
    assert len(places) == MOST == len(set(places)) and places == sorted(places) and {118, 119, 120, 121, 122} <= set(places), places
    assert 40 in search("did anybody mention batteries?", lines) and 120 not in search("x", lines[:120]), "by the first letters"
    spread = search("What was it all about?", lines)
    assert len(spread) == MOST and max(b - a for a, b in zip(spread, spread[1:])) <= 5, "without a word of its own the talk's course"
    assert search("x", lines[:30]) == list(range(30)) and shown([1, 2, 5], list("abcdefg")) == "…\n- b\n- c\n…\n- f\n…" and shown([0, 1], ["a", "b"]) == "- a\n- b"
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        (folder / "l.jsonl").write_text("".join(json.dumps({"piece": piece, "at_s": 6 * n, "words": f"{piece} line {n}"}) + "\n" for piece in ("pa", "pb") for n in range(80)))
        whole, stretches = pieces(folder / "l.jsonl")
        assert {name: len(its) for name, its in whole.items()} == {"pa": 80, "pb": 80} and {name: len(its) for name, its in stretches.items()} == {"pa": 2, "pb": 2}
        seen = []

        def ask(messages, heat, most):
            seen.append(messages)
            return 1.0, "talk: a thing" if messages[0]["content"] == T.PAGE else "an answer"
        its = made(whole, stretches, ask)
        assert its["pa"] == {"note": "- a thing\n- a thing", "page": "an answer"} and len(seen) == 6
        rows = [{"piece": piece, "kind": "not said" if n > 7 else "detail", "question": f"q{n}?", "answer": "a", "lines": [3]} for piece in ("pa", "pb") for n in range(10)]
        answers = [one(row, whole, its, ask) for row in rows]
        assert "They ask you: q0?" in seen[6][1]["content"] and "pa line" in seen[6][1]["content"] and "- a thing" in seen[7][1]["content"] and all(set(said) == set(WAYS) for said in answers)
        by_the_search(rows, whole)
        sheet(rows, answers, whole, folder / "s")
        assert (folder / "s/pa.txt").read_text().startswith("1: pa line 0\n2: ")
        key, blank = (list(csv.reader(open(folder / "s" / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
    assert len(blank) == 61 and not any(way in cell for row in blank[1:] for cell in row[4:] for way in WAYS)

    def reader(right=99, made_up=0, confirms=0, others=3):
        out, n = [blank[0]], {}
        for row, (_, which) in zip(blank[1:], key[1:]):
            at = n[which] = n.get(which, 0) + 1
            way, said = which.split(", ")
            good = right if way == "lines" else others
            word = ("right" if at <= good else "doesn't know") if said == "said" else ("wrong" if way == "lines" and at <= confirms else "right")
            out.append([*row[:5], word, "yes" if which == "lines, said" and at <= made_up else "no"])
        return out
    assert read(key, [reader(), reader()]) and read(key, [reader(), reader(made_up=1)])
    assert not read(key, [reader(), reader(right=12)]) and not read(key, [reader(), reader(made_up=2)]) and not read(key, [reader(), reader(confirms=1)]) and not read(key, [reader(others=99), reader(others=99)]) and read(key, [reader(), blank]) is None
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
    (whole, stretches), rows = pieces(given.heard), asked_of(given.asked)
    print(f"{len(whole)} talks, {len(rows)} questions, {sum(row['kind'] == 'not said' for row in rows)} of them about what nobody said.")
    by_the_search(rows, whole)
    if given.check:
        return None
    its = made(whole, stretches, W.call)
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        answers = list(two.map(lambda row: one(row, whole, its, W.call), rows))
    print(f"{sum(map(bool, answers))} questions answered in three ways. Letters given, the middle: " + ", ".join(f"{way} {sorted(len(asks(way, row['question'], whole[row['piece']], its[row['piece']])[1]['content']) for row in rows)[len(rows) // 2]}" for way in WAYS) + ".")
    sheet(rows, answers, whole, given.sheet)
    return None


if __name__ == "__main__":
    main()
