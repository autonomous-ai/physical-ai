#!/usr/bin/env python3
"""Where a question doesn't say whether its hour is the morning's or the evening's: both stretches, and no guess. A test alone: nothing of it is in the lamp's memory.

    URL=... KEY=... [MODEL=...] python3 -B either_half.py times FOUND EVENTS NEW        # one short call a question
    python3 -B either_half.py hold OLD NEW TABLE PROOFS [PROOFS...]                     # asks nobody
    python3 -B either_half.py two FOUND NEW FOUND_TWO NEW_TWO                            # those alone that got two; then `all_that_was.py lay` and `answer.py`
    python3 -B either_half.py --test

FOUND, EVENTS and OLD are `at_that_time.py`'s, TABLE is `all_that_was.py`'s, a line of PROOFS is {"id", "rows": [the log's ids]}. NEW gets {"id", "stretches": [{"from", "until"}, ...]}.
A question that got one stretch keeps OLD's, word for word, so nothing differs for it and it needn't be asked again. `hold` says for how many questions something of the proof lies within a stretch, before and now, and how wide the stretches are: a wider net would bring more by itself.
Prints numbers alone."""
import concurrent.futures
import datetime
import json
import re
import sys
import tempfile
import pathlib

import answer
import at_that_time as time_of

ASKS = """Somebody asks a small lamp on a desk about something that has been. Which stretch of time do they ask about? It lies between when its memory begins and now, and both are told \
to you, with the date of each day in between.
Answer with one line of JSON and nothing else: {"stretches": [{"from": "YYYY-MM-DD HH:MM", "until": "YYYY-MM-DD HH:MM"}]}, or {"stretches": []} if the question names no day, no hour and no part of a day.
People name an hour only roughly, so make the stretch wide enough on both sides. A day alone is that whole day. A part of a day without a day is today's, if it has been by now.
One stretch is the rule. Only where they name an hour by the clock, and neither their words nor what they ask about tell whether it was before noon or after, give two: the same hour before noon and after."""


def stretches(text):
    """What it answered, as pairs of times; none at all where the form isn't kept."""
    try:
        said = json.loads(re.search(r"\{.*\}", text, re.S)[0])["stretches"]
        got = [time_of.stretch(json.dumps(one)) for one in said]
        return None if None in got else got
    except (TypeError, ValueError, KeyError):
        return None


def times(found, events, out, ask=answer.call):
    rows = [row for row in time_of.rows_of(found) if "failed" not in row]
    begins = datetime.datetime.fromtimestamp(min(event["at"] for event in time_of.rows_of(events)) / 1000, answer.ZONE)

    def one(row):
        now = datetime.datetime.fromtimestamp(row["now_ms"] / 1000, answer.ZONE)
        try:
            got = stretches(ask([{"role": "system", "content": ASKS}, {"role": "user", "content": f"{time_of.facts(begins, now)}\n\nThe question: {row['q']}"}]))
        except RuntimeError:
            got = None
        if got is None:
            return {"id": row["id"], "failed": True}
        return {"id": row["id"], "stretches": [{"from": first.strftime(time_of.AS), "until": last.strftime(time_of.AS)} for first, last in got]}
    with concurrent.futures.ThreadPoolExecutor(answer.AT_ONCE) as pool:
        said = list(pool.map(one, rows))
    time_of.write(out, said)
    many = [len(row["stretches"]) for row in said if "stretches" in row]
    print("questions", len(said), "| no time", many.count(0), "| one stretch", many.count(1), "| two", many.count(2), "| more", sum(n > 2 for n in many), "| failed or not in the form", sum("failed" in row for row in said))


def two(found, new, found_two, new_two):
    got = [row for row in time_of.rows_of(new) if len(row.get("stretches", [])) > 1]
    names = {row["id"] for row in got}
    rows = [row for row in time_of.rows_of(found) if row["id"] in names and "failed" not in row]
    time_of.write(new_two, got)
    time_of.write(found_two, rows)
    print("questions with two stretches", len(rows))


def hold(old, new, table, *proofs):
    spans = {}
    for thing in time_of.rows_of(table):
        for name in thing["rows"]:
            spans.setdefault(name, []).append((thing["at"], thing["end"]))
    ms = lambda text: datetime.datetime.strptime(text, time_of.AS).replace(tzinfo=answer.ZONE).timestamp() * 1000  # noqa: E731
    pairs = lambda given: [(ms(one["from"]), ms(one["until"]) + 60000) for one in given]  # noqa: E731
    before = {row["id"]: pairs([row] if row.get("from") else []) for row in time_of.rows_of(old)}
    now = {row["id"]: pairs(row["stretches"]) if len(row.get("stretches", [])) > 1 else before.get(row["id"], []) for row in time_of.rows_of(new)}
    proof = {}
    for path in proofs:
        for row in time_of.rows_of(path):
            proof.setdefault(row["id"], set()).update(row["rows"])
    at = {name: [span for row in rows for span in spans.get(row, [])] for name, rows in proof.items()}
    asked = sorted(name for name, its in at.items() if its and name in before and name in now)

    def off(name, its):
        """How far the nearest of the proof lies from the nearest stretch, in hours."""
        return min((max(first - end, begin - last, 0) / 3600000 for first, last in its for begin, end in at[name]), default=None)
    was, is_ = {name: off(name, before[name]) for name in asked}, {name: off(name, now[name]) for name in asked}
    inside = {name for name in asked if was[name] == 0}
    half = {name for name in asked if was[name] and 8 <= was[name] <= 13}
    print("questions whose proof is in the table", len(asked), "| named no time: before", sum(was[name] is None for name in asked), "now", sum(is_[name] is None for name in asked))
    print("proof within a stretch: before", len(inside), "now", sum(is_[name] == 0 for name in asked), "| newly in", sum(is_[name] == 0 for name in set(asked) - inside), "| lost", sum(is_[name] != 0 for name in inside))
    print("half a day off before (8 to 13 hours)", len(half), "| of those in now", sum(is_[name] == 0 for name in half))
    print("had it within, and got a second stretch all the same", sum(len(now[name]) > 1 for name in inside), "of", len(inside))
    for word, its in (("before", before), ("now", now)):
        hours = sorted(sum(last - first for first, last in its[name]) / 3600000 for name in asked if its[name])
        print("hours searched,", word, "| middle", round(hours[len(hours) // 2], 1) if hours else "-", "| all together", round(sum(hours)))


def test():
    good = '{"stretches": [{"from": "2026-12-30 06:30", "until": "2026-12-30 07:30"}, {"from": "2026-12-30 18:30", "until": "2026-12-30 19:30"}]}'
    assert len(stretches("So: " + good)) == 2 and stretches('{"stretches": []}') == []
    for wrong in ("no idea", '{"from": null}', '{"stretches": [{"from": "x", "until": "y"}]}', '{"stretches": null}', "[]"):
        assert stretches(wrong) is None, wrong
    ms = lambda text: int(datetime.datetime.strptime(text, time_of.AS).replace(tzinfo=answer.ZONE).timestamp() * 1000)  # noqa: E731
    with tempfile.TemporaryDirectory() as folder:
        place = lambda name: str(pathlib.Path(folder) / name)  # noqa: E731
        time_of.write(place("found"), [{"id": n, "q": q, "now_ms": ms("2027-01-02 09:54")} for n, q in ((1, "at seven"), (2, "at ten"), (3, "tea"))])
        time_of.write(place("events"), [{"at": ms("2026-12-28 08:00")}])
        morning = {"from": "2026-12-30 06:30", "until": "2026-12-30 07:30"}
        time_of.write(place("old"), [{"id": 1, **morning}, {"id": 2, **morning}, {"id": 3, "from": None, "until": None}])
        times(place("found"), place("events"), place("new"), lambda asked: good if "seven" in asked[1]["content"] else json.dumps({"stretches": [morning]}) if "ten" in asked[1]["content"] else '{"stretches": []}')
        assert [len(row["stretches"]) for row in time_of.rows_of(place("new"))] == [2, 1, 0]
        time_of.write(place("table"), [{"at": ms("2026-12-30 19:00"), "end": ms("2026-12-30 19:00"), "rows": ["a"]}, {"at": ms("2026-12-30 06:00"), "end": ms("2026-12-30 06:40"), "rows": ["b"]}])
        time_of.write(place("proofs"), [{"id": 1, "rows": ["a"]}, {"id": 2, "rows": ["b"]}, {"id": 3, "rows": ["b"]}])
        two(place("found"), place("new"), place("found2"), place("new2"))
        assert [row["id"] for row in time_of.rows_of(place("found2"))] == [1] == [row["id"] for row in time_of.rows_of(place("new2"))]
        import contextlib
        import io
        with contextlib.redirect_stdout(io.StringIO()) as said:
            hold(place("old"), place("new"), place("table"), place("proofs"))
        said = said.getvalue()
        for wanted in ("before 1 now 2 | newly in 1 | lost 0", "8 to 13 hours) 1 | of those in now 1", "all the same 0 of 1", "before 1 now 1", "before | middle 1.0 | all together 2", "now | middle 2.0 | all together 3"):
            assert wanted in said, (wanted, said)
    print("test ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if given == ["--test"]:
        test()
    elif given[:1] == ["times"] and len(given) == 4:
        times(*given[1:])
    elif given[:1] == ["two"] and len(given) == 5:
        two(*given[1:])
    elif given[:1] == ["hold"] and len(given) >= 5:
        hold(*given[1:])
    else:
        sys.exit(__doc__)
