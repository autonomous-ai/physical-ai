#!/usr/bin/env python3
"""The exam's fifth sitting: the day's table with what the lamp told itself it saw (hear-m2's `seeing.py`) in it, in the third sitting's form. A test alone: nothing of it is in the lamp.

    python3 -B join.py TABLE SEEING TABLE5 [PROOFS...]    # asks nobody; then by_night.py over TABLE5 and the search as in the fourth, unchanged
    python3 -B join.py --test

Nothing is left out and nothing worded anew. Prints numbers alone.
**The exam's questions were made from just these lines: what comes out can only show that they aren't lost in the night and the search, never how good they are.**"""
import collections
import datetime
import os
import pathlib
import sys
import tempfile

import all_that_was as third
import answer
import at_that_time as time_of


def join(table, seeing, out, *proofs):
    os.umask(0o077)
    things, saw = time_of.rows_of(table), time_of.rows_of(seeing)
    assert not any(thing["sort"] == "seeing" for thing in things), "joined already"
    every = sorted(things + saw, key=lambda thing: thing["at"])
    time_of.write(out, every)
    days = collections.defaultdict(lambda: [0, 0, 0])
    for thing in every:
        size, its = len(third.line(thing)) + 1, days[f"{datetime.datetime.fromtimestamp(thing['at'] / 1000, answer.ZONE):%-d %b}"]
        its[0] += size
        if thing["sort"] == "seeing":
            its[1], its[2] = its[1] + size, its[2] + 1
    print("things", len(things), "| with what it saw", len(every), "| a day: letters in all, letters of what it saw, lines of it:", {day: tuple(its) for day, its in days.items()})
    before, now = ({name for thing in its for name in thing["rows"]} for its in (things, every))
    for path in proofs:
        proof = [set(row["rows"]) for row in time_of.rows_of(path) if row["rows"]]
        print("proofs", len(proof), "| by their ids in the table before", sum(bool(its & before) for its in proof), "| now", sum(bool(its & now) for its in proof))


def test():
    thing = lambda at, text, sort, row: {"at": at, "end": at, "times": 1, "sort": sort, "text": text, "rows": [row]}  # noqa: E731
    with tempfile.TemporaryDirectory() as folder:
        place = lambda name: str(pathlib.Path(folder) / name)  # noqa: E731
        time_of.write(place("table"), [thing(1000, "someone arrived", "arrived", "r"), thing(5000, "everyone left", "left", "s")])
        time_of.write(place("seeing"), [thing(3000, "you saw: a green bottle", "seeing", "t")])
        time_of.write(place("proofs"), [{"id": 1, "rows": ["t"]}, {"id": 2, "rows": ["r"]}, {"id": 3, "rows": ["none"]}])
        join(place("table"), place("seeing"), place("out"), place("proofs"))
        assert [one["rows"][0] for one in time_of.rows_of(place("out"))] == ["r", "t", "s"]
    print("test ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if given == ["--test"]:
        test()
    elif len(given) >= 3:
        join(*given)
    else:
        sys.exit(__doc__)
