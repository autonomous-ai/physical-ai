#!/usr/bin/env python3
"""What does the thinking copy out of its own instructions? `manners.md` tells it some fifty moments "from your days", `record.md` shows three whole records. Which of their words stand in what it writes, though nothing it was told of that moment had them?
(the PM on #13270, 31 December; `copies_its_example.py` had guessed at one, and by the record it was none.)

    what_it_copies.py RECORD --day 2026-12-31 --from 01:15 --to 05:00      # the lamp's own day record; no model
    what_it_copies.py --test

A thought **copies** a line of ours where its answer has a run of five words of it, and neither the moment nor the history it was told has that run. The day's page and what somebody asked for count as told.
**It prints the lines of our own files and numbers, and never a word of an answer.** Only lines count that stood in the opening the lamp was asked with.
Five words in a row come by chance too, so the same is counted with the words of each line in another order (`by chance`): a line stands in the table where it's copied in 1 of 100 thoughts and more, and three times as often as that.
What it can't say: whether a copied line was right there. That's for a reader, who has the lines now and can look up a few on the Mac the record is on. The labels of the record and what stands in brackets behind them are its form and no copy."""
import argparse
import collections
import datetime
import pathlib
import random
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from with_me import ZONE, of, rows, told  # noqa: E402

HERE = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought"
RUN = 5


def words(text):
    return re.findall(r"[a-z0-9_']+", text.lower().replace("\u2019", "'"))


def runs(text):
    all_ = words(text)
    return {tuple(all_[n:n + RUN]) for n in range(len(all_) - RUN + 1)}


def ours():
    """[(file, number, line)]: the moments of the manners, and the lines of the whole examples without their labels."""
    out = [("manners.md", n, line) for n, line in enumerate((HERE / "manners.md").read_text(encoding="utf-8").splitlines(), 1) if line.startswith("- ")]
    inside = False
    for n, line in enumerate((HERE / "record.md").read_text(encoding="utf-8").splitlines(), 1):
        if line.startswith("Example of a whole record"):
            inside = True
        elif inside and ":" in line:
            out.append(("record.md", n, line))
    return [one for one in out if runs(body(one))]


def body(one):
    file, _, line = one
    return line[2:] if file == "manners.md" else line.removeprefix("- ").split(":", 1)[1]


def thoughts(all_rows, begin, end):
    """[(the opening, what else it was told, its answer)] of each whole thought."""
    parts, asked = {}, {}
    for row in all_rows:
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and of(row, "facts", "cause") in ("clock", "change") and begin <= (row.get("at_ms") or 0) < end:
            each = [told(one.get("content"), parts) or "" for one in of(row, "words", "messages") or []]
            if len(each) > 1:
                asked[row["id"]] = each
        elif row.get("what") == "answered" and row.get("id") in asked and of(row, "facts", "ended") == "whole":
            each = asked.pop(row["id"])
            yield each[0], "\n".join(each[1:]), of(row, "words", "text") or ""


def label(answer, run):
    """The line of its record that has `run`."""
    for line in answer.splitlines():
        name, colon, rest = line.strip(" -*").partition(":")
        if colon and run in runs(rest):
            return name.strip(" *").lower() if len(name) < 20 else "?"
    return "?"


def count(all_, lines, dice):
    """(how many thoughts, {line: [thoughts that copy it, by chance]}, {line: where in the record})"""
    ordered = {one: runs(body(one)) for one in lines}
    mixed = {}
    for one in lines:
        other = words(body(one))
        dice.shuffle(other)
        mixed[one] = runs(" ".join(other))
    seen, copied, places, stands = 0, collections.defaultdict(lambda: [0, 0]), collections.defaultdict(collections.Counter), {}
    for opening, moment, answer in all_:
        seen += 1
        here = stands.setdefault(hash(opening), [one for one in lines if one[2] in opening])
        # What stands in the opening beside our own files, the page of the day and what they asked for, was told as well.
        rest = "\n".join(line for line in opening.splitlines() if not any(line == one[2] for one in lines))
        new = runs(answer) - runs(moment) - runs(rest)
        for one in here:
            hit = ordered[one] & new
            if hit:
                copied[one][0] += 1
                places[one][label(answer, min(hit))] += 1
            copied[one][1] += bool(mixed[one] & new)
    return seen, copied, places


def tell(seen, copied, places):
    print(f"{seen} whole thoughts\n")
    if not seen:
        return []
    table = [(one, hit, chance) for one, (hit, chance) in copied.items() if 100 * hit >= seen and hit >= 3 * chance]
    print("| of 100 thoughts | thoughts | by chance | where in its record | our line |\n|---:|---:|---:|---|---|")
    for one, hit, chance in sorted(table, key=lambda row: -row[1]):
        where = ", ".join(f"{name} {n}" for name, n in places[one].most_common(3))
        print(f"| {100 * hit / seen:.1f} | {hit} | {chance} | {where} | {one[0]}:{one[1]} {body(one).strip()[:110]} |")
    if not table:
        print("| - | - | - | - | none is copied in 1 of 100 |")
    less = sum(hit > 0 for hit, _ in copied.values()) - len(table)
    print(f"\n{less} more of our lines are copied less often than that.")
    return table


def test():
    lines = ours()
    assert len([one for one in lines if one[0] == "manners.md"]) > 30 and any(one[0] == "record.md" for one in lines)
    manner, record = next(one for one in lines if one[0] == "manners.md"), next(one for one in lines if one[0] == "record.md")
    opening = f"You are a lamp\n{manner[2]}\n{record[2]}\nPage: Ana likes the green tea very much"
    ask = lambda name, moment, cause="change": {"what": "asked", "id": name, "at_ms": 5, "facts": {"cause": cause}, "words": {"messages": [{"content": opening}, {"content": moment}]}}  # noqa: E731
    answer = lambda name, text: {"what": "answered", "id": name, "facts": {"ended": "whole"}, "words": {"text": text}}  # noqa: E731
    copy = "thought: " + body(manner)
    all_ = [ask("a", "a cup"), answer("a", copy), ask("b", "you wrote: " + body(manner)), answer("b", copy), ask("c", "x"), answer("c", "thought: Ana likes the green tea very much"), ask("d", "x", "skills"), answer("d", copy), ask("e", "x"), answer("e", "seeing: " + body(record))]
    seen, copied, places = count(thoughts(all_, 0, 10), lines, random.Random(3))
    # Told of it, or of the page, it's no copy; and a skill's question is no thought.
    assert seen == 4 and copied[manner][0] == 1 and copied[record][0] == 1 and sum(hit for hit, _ in copied.values()) == 2, dict(copied)
    assert places[manner] == {"thought": 1}
    assert [row[0] for row in tell(seen, copied, places)] == [manner, record]
    assert tell(200, copied, places) == [] and tell(0, {}, {}) == []
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.record:
        sys.exit("which record?")
    at = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000  # noqa: E731
    tell(*count(thoughts(rows(given.record), at(given.begin), at(given.to)), ours(), random.Random(1)))


if __name__ == "__main__":
    main()
