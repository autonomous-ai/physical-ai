#!/usr/bin/env python3
"""Asked again and again about one and the same scene, does it begin to see somebody who isn't there? At noon on 30 Dec the fifteenth thought about one unchanged picture did (the PM, 8212375034 on #13196). From the thinking's own record; no model is asked, no word is printed.

    what_it_invents.py RECORD --day 2026-12-30 --from 01:26 --to 02:26 [--kept FILE]        as same_result.py
    what_it_invents.py --test

Only thoughts with nobody there by `world/state`: no face in view and `here.someone` false. **Invented:** its own `the people:` line, written with that picture, names somebody who is there, by the measure of `what_it_sees.py` with "others" as somebody.
The world misses who sits with their back to the lamp, so among people this says less. **An hour whose pictures show an empty room is the one to go by.**
**How many times it was asked since something changed:** 0 is a thought that the gate would have asked (`--kept`, or the stand-in of `same_result.py`), 1 the next one, and so on.

**Set on 30 Dec, 13:45, before any run:** asking again makes it invent if from the fifth time on it does so at least one and a half times as often as in the thoughts that would be asked, *and* a shuffle of the same thoughts gives that less than once in twenty. Fewer than twenty inventions: too few to say.
For the table beside "how much less": invented an hour, all of its thoughts and those that would still be asked."""
import argparse
import datetime
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_result as same  # noqa: E402
import with_me  # noqa: E402

sees = same.sees
GROUPS = ((0, 0, "asked by the gate as well"), (1, 4, "1st to 4th time more"), (5, 14, "5th to 14th"), (15, 10**9, "15th and later"))
SHUFFLES = 2_000


def invents(words):
    return sees.somebody(words) or bool(sees.OTHERS.search(words)) and not sees.NOBODY.search(words)


def nobody(world):
    return not (world.get("people_in_view") or 0) and with_me.of(world, "here", "someone") is False


def count(found, kept):
    """[(how many times asked since something changed, whether it names somebody)] of the thoughts with nobody there. `found`: with `empty` and `people`."""
    out, since = [], 0
    for step in found:
        since = 0 if step["id"] in kept else since + 1
        if step["empty"] and step["people"]:
            out.append((since, invents(step["people"])))
    return out


def tell(rows, hours):
    share = lambda some: sum(one for _, one in some) / len(some) if some else 0  # noqa: E731
    print(f"{len(rows)} thoughts with nobody there in {hours:.2f} h\n\n| asked | thoughts | names somebody | of 100 | an hour |\n|---|---:|---:|---:|---:|")
    for low, high, name in GROUPS:
        its = [row for row in rows if low <= row[0] <= high]
        print(f"| {name} | {len(its)} | {sum(one for _, one in its)} | {100 * share(its):.1f} | {sum(one for _, one in its) / hours:.1f} |")
    every = sum(one for _, one in rows)
    print(f"| **all** | {len(rows)} | {every} | {100 * share(rows):.1f} | {every / hours:.1f} |")
    first, late = [row for row in rows if row[0] == 0], [row for row in rows if row[0] >= 5]
    if every < 20 or len(first) < 20 or len(late) < 20:
        said = "too few to say"
    else:
        gap, marks, draw = share(late) - share(first), [one for _, one in rows if _ == 0 or _ >= 5], random.Random(1)
        hits = 0
        for _ in range(SHUFFLES):
            draw.shuffle(marks)
            hits += sum(marks[len(first):]) / len(late) - sum(marks[:len(first)]) / len(first) >= gap
        said = "yes" if share(late) >= 1.5 * share(first) and gap > 0 and hits * 20 < SHUFFLES else "not shown"
        print(f"\nfrom the 5th time on {100 * share(late):.1f} of 100, in those the gate asks {100 * share(first):.1f}; a shuffle gives as much in {hits} of {SHUFFLES}")
    print(f"\n**asking again makes it invent: {said}**")
    return said


def steps(folder, since, until):
    """`same_result.steps`, and of each thought whether nobody was there and its `the people:` line."""
    worlds, texts = {}, {}
    for row in with_me.rows(folder):
        if row.get("by") == "stream" and row.get("what") == "facts":
            worlds[row["id"]] = nobody(with_me.of(row, "words", "world") or {})
        elif row.get("by") == "stream" and row.get("what") == "answered":
            texts[row["id"]] = sees.field(with_me.of(row, "words", "text") or "", "the people")
    return [{**step, "empty": worlds.get(step["id"], False), "people": texts.get(step["id"], "")} for step in same.steps(folder, since, until)]


def test():
    assert invents("one, at the desk") and invents("others work behind it") and not invents("no one here") and not invents("nobody") and not invents("no others")
    assert nobody({"here": {"someone": False}}) and not nobody({"here": {"someone": True}}) and not nobody({"people_in_view": 1, "here": {"someone": False}}) and not nobody({})

    def lamp(chance):
        """Each 20th thought is asked by the gate; one names somebody by `chance(times asked since)`."""
        draw = random.Random(5)
        return [{"id": f"s-{n}", "empty": True, "people": "one, at the desk" if draw.random() < chance(n % 20) else "no one here"} for n in range(2_000)], {f"s-{n}" for n in range(0, 2_000, 20)}
    assert tell(count(*lamp(lambda n: 0.02 + 0.012 * n)), 2.0) == "yes"
    assert tell(count(*lamp(lambda n: 0.1)), 2.0) == "not shown"
    assert tell(count(*lamp(lambda n: 0.004)), 2.0) == "too few to say"
    # Somebody there, or an answer without that line, is no case; the count of times goes on through it.
    rows = count([{"id": "a", "empty": True, "people": "nobody"}, {"id": "b", "empty": False, "people": "one"}, {"id": "c", "empty": True, "people": ""}, {"id": "d", "empty": True, "people": "one"}], {"a"})
    assert rows == [(0, False), (3, True)], rows
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--kept")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)  # noqa: E731
    found = steps(given.record, ms(given.begin), ms(given.to))
    if len(found) < 2:
        sys.exit(f"NOTHING READ from {given.begin} to {given.to}: is it the record of the memory the lamp was on?")
    kept = set(open(given.kept).read().split()) if given.kept else same.stand_in(found)[0]
    if not any(step["id"] in kept for step in found):
        sys.exit("none of the ids given is a whole thought of that time")
    print(f"{len(found)} whole thoughts, {sum(step['id'] in kept for step in found)} asked by {'the ids given' if given.kept else 'the stand-in, which knows no picture'}")
    return tell(count(found, kept), (found[-1]["at"] - found[0]["at"]) / same.HOUR or 1)


if __name__ == "__main__":
    main()
