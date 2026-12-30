#!/usr/bin/env python3
"""A thought was worth it if something would be missing without it: it did something itself, or it was the first to hold what the lamp later said, did or answered by (the PM asks for that one line, 8217553542 on
#13196, 30 December). How many of an hour's thoughts were, and begun by what? For the first measure of the product owner's piece: no wasted call. No model is asked, and no word is printed.

    worth_it.py RECORD --day 2026-12-31 --old 08:30 09:30 [--old 14:45 15:45] --new 09:45 10:45 [--new 13:30 14:30] [--bus FILE...]        RECORD: the folder with `day.*.jsonl`
    worth_it.py --test

Each thought stands in one row, the first that fits:
- **did something new**: with `--bus` a move, a light, a skill or a remark that began or was said; without, one it wished. New as `same_result.py` has it: not alike to one of its kind in the ten minutes before
- **noted something new**: a note or a wish for later, that nobody has noticed yet
- **held it first**: it did nothing, and was the first of the hour to put down (seen, heard, of the people) a word that the lamp later said, or did something by. Not a word somebody had spoken, and in what it did not one that thought saw itself.
  *Alone*: no other thought had it by then. Else a later one would have done as well
- **nothing came of it**: *that is not "wasted".* Among people who talk, to say nothing is often right, and that it kept quiet stands in no record. So the share says how two hours differ, never how good one is

**What chance gives:** what it said and did in the *other* stretches, held against the thoughts of this one at the same minute, as many things as here. "Held it first" says something only as far as it is over that. *A cup that stood there in both
hours counts as chance too, so it is rather too much.* With one stretch alone there is nothing to hold against.
**Bar, set on 30 December, 18:50, before this read anything,** for the new hours together against the old ones together: 8 of 10 as many that were worth it an hour, or more. That is the numerator; that a door saves is
the denominator, and stands beside it. Under 20 in the old ones: too few to say. **Under two hours on a side it can't be told yet,** unless it's under a half and 8 of 10 would hardly ever show so few: one hour is a throw, and a lamp just as good would miss it one time
in three (Reviewer 6 and Quiet 2, #13196; as `by_the_hour.py --alive`). *It goes by words:* "mug" for "cup" is another, and a move that names nothing has no ground here."""
import argparse
import bisect
import collections
import datetime
import json
import pathlib
import re
import sys
import tempfile

import by_the_hour
import lost_remarks
import same_result as same
import with_me
from same_result import HOUR, MINUTE, sees

NOTES = ("a note", "a wish for later")
ROWS = ("did something new", "noted something new", "held it first, alone", "held it first, others later", "nothing came of it")
WORTH = ROWS[:4]
STILL = {"nothing", "none", "lamp", "you", "they", "them", "their", "he", "she", "his", "her", "him", "one", "someone", "somebody", "nobody", "person", "people"}


def begun_by(folder):
    """{the thought: the word its program gives for why it began}"""
    return {row["id"]: (row.get("facts") or {}).get("new") or "not told" for row in with_me.rows(folder) if row.get("by") == "stream" and row.get("what") == "asked" and (row.get("facts") or {}).get("round") == 1 and row["facts"].get("cause") in ("clock", "change")}


def later(found, talk):
    """[(ms, the words, its own thought or None)] of what it said and of what it did by words it was told: for each the words somebody had spoken are left out, and those the thought saw itself."""
    spoken = sorted([(at, words) for at, _, words, _ in talk if words] + [(one["at"], one["heard"]) for one in found if one["heard"]], key=lambda one: one[0])
    when = [at for at, _ in spoken]

    def bare(words, at):
        near = spoken[bisect.bisect_left(when, at - HOUR):bisect.bisect_right(when, at)]
        return words - STILL - frozenset().union(*(its for _, its in near))
    out = [(at, bare(said, at), lost_remarks.step(cause) if cause else None) for at, said, _, cause in talk if said]
    for one in found:
        for kind, words in one["deeds"]:
            # What it said stands above, with the words as they were said.
            if kind not in (*NOTES, "a feeling that shows", "a remark"):
                out.append((one["at"], bare((sees.bag(words) & sees.bag(one["page"])) - one["sensed"], one["at"]), one["id"]))
    return [one for one in out if one[1]]


def held_first(found, things):
    """{the thought: whether it alone had it}"""
    held = collections.defaultdict(list)
    for one in sorted(found, key=lambda one: one["over"]):
        for word in one["sensed"]:
            held[word].append((one["over"], one["id"]))
    out = {}
    for at, words, whose in things:
        for word in words:
            its = held.get(word, ())
            its = its[bisect.bisect_left(its, (at - HOUR, "")):bisect.bisect_right(its, (at, "~"))]
            if its and its[0][1] != whose:
                name = its[0][1]
                out[name] = out.get(name, False) or not any(other not in (name, whose) for _, other in its)
    return out


def sort(found, new, first, began):
    """{the thought: its row}"""
    did, noted = set(), set()
    for n, kind, _, is_new in new:
        name = found[n]["id"]
        if is_new and kind in NOTES:
            noted.add(name)
        elif is_new and kind != "a feeling that shows" and (began is None or (name, kind) in began):
            did.add(name)
    return {one["id"]: ROWS[0] if one["id"] in did else ROWS[1] if one["id"] in noted else ROWS[4] if one["id"] not in first else ROWS[2] if first[one["id"]] else ROWS[3] for one in found}


def part(folder, begin, end, why, began=None):
    """What `tell` prints of one stretch. What it had done and noted before it isn't new in it; what it held is counted within the stretch alone, so that each has as long to come to something."""
    talk = []
    whole = same.steps(folder, begin - HOUR, end, talk)
    new = same.news(whole)
    before = sum(one["at"] < begin for one in whole)
    found = whole[before:]
    new = [(n - before, *rest) for n, *rest in new if n >= before]
    things = later(found, [one for one in talk if one[0] >= begin])
    rows = sort(found, new, held_first(found, things), began)
    return {"hours": (end - begin) / HOUR, "rows": rows, "why": {name: why.get(name, "not told") for name in rows}, "begin": begin, "things": things, "sorts": lambda some: sort(found, new, held_first(found, some), began)}


def by_chance(one, others):
    """How many would have held first what was said and done in the `others`, for as many things as here; None with no other to hold against."""
    each = []
    for other in others:
        if other["things"]:
            moved = [(at - other["begin"] + one["begin"], words, None) for at, words, _ in other["things"]]
            each.append(sum(row in ROWS[2:4] for row in one["sorts"](moved).values()) * len(one["things"]) / len(moved))
    return round(sum(each) / len(each)) if each else None


def tell(old, new=()):
    """`old` and `new`: [(its name, what `part` gives)]. The verdict of the new hours together against the old."""
    parts = [*old, *new]
    print("| of the whole thoughts | " + " | ".join(name for name, _ in parts) + " |\n|---|" + "---:|" * len(parts))
    line = lambda name, each: print(f"| {name} | " + " | ".join(each) + " |")  # noqa: E731
    counts = [collections.Counter(one["rows"].values()) for _, one in parts]
    worth = [sum(count[row] for row in WORTH) for count in counts]
    of = lambda n, many: f"{100 * n / many:.0f}" if many else "–"  # noqa: E731
    line("an hour", [f"{len(one['rows']) / one['hours']:.0f}" for _, one in parts])
    for row in ROWS:
        line(row, [f"{count[row]}, {of(count[row], sum(count.values()))} of 100" for count in counts])
    line("*held it first, by chance*", ["–" if n is None else f"*{n}*" for n in (by_chance(one, [other for _, other in parts if other is not one]) for _, one in parts)])
    line("*things it said, or did by a word*", [f"*{len(one['things'])}*" for _, one in parts])
    line("**worth it, of 100**", [f"**{of(n, len(one['rows']))}**" for n, (_, one) in zip(worth, parts)])
    line("**worth it, an hour**", [f"**{n / one['hours']:.0f}**" for n, (_, one) in zip(worth, parts)])
    names = collections.Counter(why for _, one in parts for why in one["why"].values())
    print("\n| begun by, thoughts and those worth it | " + " | ".join(name for name, _ in parts) + " |\n|---|" + "---:|" * len(parts))
    for why, _ in names.most_common():
        line(why, [f"{len(its)}, {sum(one['rows'][name] in WORTH for name in its)}" for _, one in parts for its in [[name for name, its_why in one["why"].items() if its_why == why]]])
    if not new:
        return None
    many, hours, thoughts = ([sum(some) for some in (its[:len(old)], its[len(old):])] for its in (worth, [one["hours"] for _, one in parts], [len(one["rows"]) for _, one in parts]))
    if many[0] < 20:
        said, share = "too few to say", 0
    else:
        share = (many[1] / hours[1]) / (many[0] / hours[0])
        few = sum(by_the_hour.chance((many[0], hours[0]), (many[1], hours[1]), 0.8)[:many[1] + 1])
        said = ("held" if share >= 0.8 else "MISSED") if min(hours) >= 2 else "under a half" if share < 0.5 and few <= 0.05 else "can't be told yet"
    print(f"\nthe new hours together, {hours[1]:.1f}, against the old, {hours[0]:.1f}: {share:.2f} times as many an hour that were worth it, {(thoughts[1] / hours[1]) / (thoughts[0] / hours[0]):.2f} times as many thoughts: **{said}**")
    return said


def test():
    word = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    base = {"cause": "clock", "page": "", "facts": "", "where": "nobody", "deeds": [], "thought": frozenset(), "heard": frozenset(), "sensed": frozenset()}
    one = lambda n, *sensed, **more: {**base, "id": f"s-{n}", "at": n * 10_000, "over": n * 10_000 + 2_000, "sensed": frozenset(sensed), **more}  # noqa: E731
    found = [one(0, "cup"), one(1, "key"), one(2, "key", "cup"), one(3, "wallet"), one(4, "moon"), one(5, deeds=[("a move", "look at the key")], page="a key, 40 s ago"), one(6, deeds=[("a note", "today: a dog")])]
    talk = [(35_000, frozenset({"cup"}), frozenset(), None), (45_000, None, frozenset({"wallet"}), None), (46_000, frozenset({"wallet"}), frozenset(), None), (60_000, frozenset({"moon"}), frozenset(), "s-4-0")]
    things = later(found, talk)
    assert [(at, words) for at, words, _ in things] == [(35_000, {"cup"}), (60_000, {"moon"}), (50_000, {"key"})], things
    # The cup: s-0 first, s-2 later. The key: s-1 first. The wallet somebody named. The moon it said itself, and held itself.
    assert held_first(found, things) == {"s-0": False, "s-1": False}, held_first(found, things)
    assert held_first(found[:2] + found[3:], things) == {"s-0": True, "s-1": True}
    rows = sort(found, same.news(found), held_first(found, things), None)
    assert [rows[f"s-{n}"] for n in range(7)] == [ROWS[3], ROWS[3], ROWS[4], ROWS[4], ROWS[4], ROWS[0], ROWS[1]], rows
    assert sort(found, same.news(found), {}, set())["s-5"] == ROWS[4] and sort(found, same.news(found), {}, {("s-5", "a move")})["s-5"] == ROWS[0], "a wish that never began did nothing"

    # A whole record: the lamp of 360 thoughts an hour, of which every sixth sees a thing it is asked about later; a door that keeps just these; and one that keeps the others.
    def day(folder, begin, keep, name):
        rows, about = [], {"by": "stream"}
        for n in range(360):
            at, thing = begin + n * 10_000, f"thing{name}{word(n)}"
            if keep(n):
                rows += [{**about, "id": f"{name}-{n}", "at_ms": at, "what": "asked", "facts": {"round": 1, "cause": "change", "new": "event" if n % 6 == 0 else "own"}, "words": {"messages": [{"role": "user", "content": "Now:"}]}},
                         {**about, "id": f"{name}-{n}", "at_ms": at + 2_000, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: {thing if n % 6 == 0 else 'a desk'}\nthe people: nobody\nactions: none"}}]
            if n % 6 == 0 and n < 300:
                rows += [{"by": "talker", "id": f"d-{name}-{n}", "at_ms": at + 300_000, "what": "ended", "facts": {"cause": "line", "said": True}, "words": {"sent": f"Your {thing}!"}}]
        pathlib.Path(folder, f"day.{name}.jsonl").write_text("\n".join(map(json.dumps, sorted(rows, key=lambda row: row["at_ms"]))))
    start = 1_800_000_000_000
    with tempfile.TemporaryDirectory() as folder:
        for name, hour, keep in (("a", 0, lambda n: True), ("b", 3, lambda n: n % 6 == 0), ("c", 6, lambda n: n % 6), ("d", 9, lambda n: n % 60 == 0)):
            day(folder, start + hour * HOUR, keep, name)
        why = begun_by(folder)
        parts = [(name, part(folder, start + hour * HOUR, start + (hour + 1) * HOUR, why)) for name, hour in (("before", 0), ("keeps what matters", 3), ("keeps the rest", 6), ("keeps few", 9))]
    print()
    before, matters, rest, few = parts
    # One hour each shows only the worst; two of each are judged.
    assert [tell([before], [one]) for one in (matters, rest, few)] == ["can't be told yet", "under a half", "under a half"]
    assert [tell([before] * 2, [one] * 2) for one in (matters, rest, few)] == ["held", "MISSED", "MISSED"] and tell([before]) is None
    assert sum(row in WORTH for row in parts[0][1]["rows"].values()) == 50
    # Things nobody saw in the other hour are no chance; the same things in both are all of it, and half as many things there count twice.
    assert by_chance(parts[0][1], [parts[1][1]]) == 0 and by_chance(parts[0][1], [parts[0][1]]) == 50 and by_chance(parts[0][1], []) is None
    assert by_chance(parts[0][1], [{**parts[0][1], "things": parts[0][1]["things"][:25]}]) == 50
    assert tell([few] * 2, [before] * 2) == "too few to say"
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--old", nargs=2, action="append", default=[], metavar=("FROM", "TO"))
    given.add_argument("--new", nargs=2, action="append", default=[], metavar=("FROM", "TO"))
    given.add_argument("--bus", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.record or not given.old:
        sys.exit("RECORD and at least one --old FROM TO")
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    spans = [(f"{begin} to {end}", ms(begin), ms(end)) for begin, end in given.old + given.new]
    began = None
    if given.bus:
        lost_remarks.real_talk.WANTED = ("act/request", "act/progress", "mind/decision", "voice/line")
        told = [row for file in given.bus for row in lost_remarks.real_talk.rows(file) if any(begin <= row[0] < end + MINUTE for _, begin, end in spans)]
        bare = [name for name, begin, end in spans if not any(begin <= row[0] < end for row in told)]
        if bare:
            sys.exit(f"NOTHING READ on the bus for {', '.join(bare)}")
        began = same.carried(told)
    why = begun_by(given.record)
    parts = [(name, part(given.record, begin, end, why, began)) for name, begin, end in spans]
    empty = [name for name, one in parts if len(one["rows"]) < 2]
    if empty:
        sys.exit(f"NOTHING READ in {', '.join(empty)}: is it the record of the memory the lamp was on?")
    return tell(parts[:len(given.old)], parts[len(given.old):])


if __name__ == "__main__":
    main()
