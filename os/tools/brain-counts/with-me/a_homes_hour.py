#!/usr/bin/env python3
"""One busy lamp's hour as a healthy home's lamp would ask it: a file such as print 4692, without the skill questions that have nothing on offer there (`what_must_be_so.py --home`,
as it ships, the air `once`). For Backend's play with 10 and with 20 lamps (the PM, 8260015684 on #13392). No model, no key.

    python3 -B a_homes_hour.py HOUR.jsonl RECORD OUT.jsonl --day 2026-12-31 --begin 13:30 [--without 08:07:11-08:29:09 ...]
    python3 -B a_homes_hour.py --test

HOUR has no words in it, only lengths and times, and OUT hasn't either. RECORD as in `what_must_be_so.py`; it is read from `--from` (8:00) on, as a wish may have begun before the hour.

**Which go.** A question in HOUR is found in RECORD by its time (0.2 s). One that isn't there, a second round or one that was let go, goes or stays with the question before it.
Everything else stays to the letter and at its time.

**What has to be laid anew.** A line says how many letters from its beginning on stand in an earlier line too (`same_as_an_earlier_one`, `earlier_row`, at most 120 s old), or in the last of its kind.
Where that line is gone, it is what still stands in one that stayed: two that share their beginning with a third share the shorter of the two with each other. So what is known already is
never told as more than it is."""
import argparse, collections, contextlib, datetime, io, json, pathlib, sys, tempfile  # noqa: E401

import what_must_be_so as so
from with_me import ZONE

NEAR_MS, KNOWN_S = 200, 120.05


def shared(rows, one, other):
    """The letters from their beginning on that `one` and `other` have in common, by the lines that each names."""
    def up(at):
        least, seen = float("inf"), {at: float("inf")}
        while rows[at].get("earlier_row"):
            least = min(least, rows[at]["same_as_an_earlier_one"])
            at = rows[at]["earlier_row"] - 1
            seen[at] = least
        return seen
    mine, its = up(one), up(other)
    return max((min(mine[at], its[at]) for at in mine.keys() & its.keys()), default=0)


def gone(rows, asked):
    """Which lines go; `asked`: (ms from the hour's beginning, whether anything is on offer) of each question in the record."""
    out, found, last = set(), 0, True
    for at, row in enumerate(rows):
        if row["kind"] != "skills":
            continue
        ms = row["s"] * 1000
        near = min(asked, key=lambda one: abs(one[0] - ms), default=None)
        if near and abs(near[0] - ms) <= NEAR_MS:
            found, last = found + 1, near[1]
        elif any(one[0] <= ms for one in asked):
            last = max((one for one in asked if one[0] <= ms), key=lambda one: one[0])[1]
        if not last:
            out.add(at)
    return out, found


def without(rows, out):
    stay = [at for at in range(len(rows)) if at not in out]
    place = {at: n + 1 for n, at in enumerate(stay)}
    before, new = {}, []
    for at, row in enumerate(rows):
        if row.get("earlier_row"):
            assert row["earlier_row"] <= at, f"line {at + 1} names one behind it"
        kind, last = row["kind"], before.get(row["kind"])
        before[kind] = at
        if at in out:
            continue
        row = dict(row)
        if row.get("earlier_row"):
            if row["earlier_row"] - 1 in out:
                each = [(shared(rows, at, one), one) for one in stay if one < at and row["s"] - rows[one]["s"] <= KNOWN_S]
                much, one = max(each, default=(0, None))
                row["same_as_an_earlier_one"], row["earlier_row"] = (much, place[one]) if much else (0, None)
            else:
                row["earlier_row"] = place[row["earlier_row"] - 1]
        if last in out:
            much = row["same_as_the_last_of_its_kind"]
            while last in out:
                much = min(much, rows[last]["same_as_the_last_of_its_kind"])
                last = max((one for one in range(last) if rows[one]["kind"] == kind), default=None)
            if last is None:
                row["same_as_the_last_of_its_kind"], row["seconds_since_that"] = 0, None
            else:
                much = max(much, shared(rows, at, last))
                row["same_as_the_last_of_its_kind"], row["seconds_since_that"] = much, round(row["s"] - rows[last]["s"], 1)
        new.append(row)
    return new


def told(rows, new, found):
    skills = [sum(row["kind"] == "skills" for row in each) for each in (rows, new)]
    print(f"{len(rows)} questions, {len(new)} stay. Skill questions: {skills[0]}, of them {found} found in the record; {skills[0] - skills[1]} left out, {skills[1]} stay.")
    print("\n| | as it was | a home's |\n|---|---:|---:|")
    print("| letters sent, 1000 | " + " | ".join(f"{sum(row['letters_in'] for row in each) / 1000:.0f}" for each in (rows, new)) + " |")
    if "earlier_row" in rows[0]:
        print("| of them in no earlier line, 1000 | " + " | ".join(f"{sum(row['letters_in'] - row.get('same_as_an_earlier_one', 0) for row in each) / 1000:.0f}" for each in (rows, new)) + " |")
    print("| letters answered, 1000 *(without the thinking aloud, and not of the short questions of the talk)* | " + " | ".join(f"{sum(row.get('letters_out') or 0 for row in each) / 1000:.0f}" for each in (rows, new)) + " |")


def test():
    def row(s, kind, letters, same=0, earlier=None, last=0, since=None):
        return {"s": s, "kind": kind, "letters_in": letters, "same_as_the_last_of_its_kind": last, "seconds_since_that": since, "letters_out": 9, "same_as_an_earlier_one": same, "earlier_row": earlier}
    rows = [
        row(1.0, "full thought", 100),
        row(2.0, "skills", 120, 100, 1),
        row(9.0, "full thought", 140, 80, 2, 80, 8.0),
        row(10.0, "skills", 150, 140, 3, 70, 8.0),
        row(10.4, "skills", 160, 150, 4, 150, 0.4),
        row(20.0, "skills", 170, 145, 4, 145, 9.6),
        {"s": 21.0, "kind": "mind: who a line is for", "letters_in": 7, "tokens_out": 3},
        row(200.0, "full thought", 90, 0, None, 80, 191.0),
    ]
    # The first and the third question have nothing on offer; the fifth line is the third's second round.
    out, found = gone(rows, [(2_050, False), (9_990, False), (20_100, True)])
    assert (out, found) == ({1, 3, 4}, 3)
    new = without(rows, out)
    assert [one["s"] for one in new] == [1.0, 9.0, 20.0, 21.0, 200.0]
    # Named the question that's gone, and shares as much with the thought beneath it.
    assert (new[1]["same_as_an_earlier_one"], new[1]["earlier_row"]) == (80, 1)
    assert (new[2]["same_as_an_earlier_one"], new[2]["earlier_row"]) == (140, 2)
    assert (new[2]["same_as_the_last_of_its_kind"], new[2]["seconds_since_that"]) == (0, None)
    assert new[3:] == rows[6:]
    # Two that named the same one, which is gone: the second has the shorter of the two from the first. Too long ago, it has nothing.
    twins = [row(1.0, "skills", 100), row(2.0, "full thought", 90, 60, 1), row(3.0, "full thought", 90, 50, 1, 50, 1.0), row(121.9, "face", 90, 70, 1)]
    new = without(twins, {0})
    assert [(one["same_as_an_earlier_one"], one["earlier_row"]) for one in new] == [(0, None), (50, 1), (60, 1)]
    twins[3]["s"] = 130.0
    assert without(twins, {0})[2]["earlier_row"] is None
    assert without(rows, set()) == rows
    with contextlib.redirect_stdout(io.StringIO()) as said:
        told(rows, without(rows, out), 3)
    assert "8 questions, 5 stay. Skill questions: 4, of them 3 found in the record; 3 left out, 1 stay." in said.getvalue()
    # The file of this morning has no `earlier_row`.
    old = [{name: value for name, value in one.items() if "earlier" not in name} for one in rows]
    assert without(old, {4})[4]["same_as_the_last_of_its_kind"] == 145
    # What nobody finds in the record stays: no record, nothing left out.
    assert gone(rows, []) == (set(), 0)
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "out.jsonl"
        written(path, rows)
        assert read(path) == rows
    print("test: green")


def read(path):
    return [json.loads(line) for line in pathlib.Path(path).read_text(encoding="utf-8").splitlines()]


def written(path, rows):
    pathlib.Path(path).write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("hour", nargs="?")
    given.add_argument("record", nargs="?")
    given.add_argument("out", nargs="?")
    given.add_argument("--day", default="2026-12-31")
    given.add_argument("--begin", default="13:30")
    given.add_argument("--from", dest="since", default="08:00")
    given.add_argument("--without", nargs="+", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.out:
        sys.exit("HOUR, RECORD and OUT, please")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M" + ":%S" * (clock.count(":") == 2)).replace(tzinfo=ZONE).timestamp() * 1000)
    rows, begin = read(given.hour), ms(given.begin)
    found, _ = so.read(given.record, ms(given.since), begin + 3_600_000)
    spans = [tuple(map(ms, span.split("-"))) for span in given.without]
    found = [one for one in found if not any(since <= one["at"] <= until for since, until in spans)]
    asked = [(one["at"] - begin, bool(on)) for one, on in zip(found, so.home(found, "shipped", "once")) if one["at"] >= begin - NEAR_MS]
    out, many = gone(rows, asked)
    skills = collections.Counter(row["kind"] for row in rows)["skills"]
    if 2 * many < skills:
        sys.exit(f"NOTHING WRITTEN: only {many} of {skills} skill questions of the hour stand in the record at their time. Another day, or another beginning?")
    new = without(rows, out)
    written(given.out, new)
    return told(rows, new, many)


if __name__ == "__main__":
    main()
