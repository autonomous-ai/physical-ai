#!/usr/bin/env python3
"""The build that asks only when something has changed, beside today's: does as much come of it, an hour? From the lamp's own records; no model is asked, no word is printed.

    by_the_hour.py --record FOLDER [FOLDER...] --bus FILE [FILE...] --old "2026-12-30 08:02/10:20" [--old ...] --new "2026-12-30 17:00/18:00" [--new ...]
    by_the_hour.py --test
    topics: world/state act/request act/progress mind/decision voice/line

Each span is cut into hours from its beginning. An hour counts for a place, *with me*, *in the room* or *nobody* (`with_me.where`), if people were so for half of it at least, by `world/state` second by second and not by the thoughts: the new build has fewer of those. What came of it and was new is `same_result.py`'s: carried out (a remark said, a move, a light, a skill; no feeling, which shows with nearly every thought), and noted.

**Bar, set on 30 Dec, 12:31 and 12:35, before any hour of the new build:** at a place, what was carried out an hour isn't under the lowest of the old hours there, and the same for what was noted. The middle of the old ones stands beside it: one dead hour makes the lowest say little (Reviewer 5). **Fewer than three old hours at a place, or none new: too few.**
**And under three new hours it says "not shown to be the same", held or not** (Reviewer 6, 8211824760, before the first new hour): by this morning's numbers a build that brings half as much would pass one time in four, and one that's as good would fail one time in five. The plain numbers stand beside it.
**Of those no move:** a remark, a light, a skill. It stands beside, without a bar of its own: fewer unasked moves are wanted (row 3), so a build that only holds stiller isn't to look like one that has grown dull.
It muses less when nothing happens, and that's wanted: the thoughts are shown and have no bar.
*It can't say* that the hours were alike. Another hour has other people in it; whether a change was noticed says Mirror PM's list with a known truth."""
import argparse
import collections
import datetime
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_result as same  # noqa: E402
import with_me  # noqa: E402

HOUR, LEAST_S = same.HOUR, 1_800
HALVES = ("carried out", "noted")


def placed(row):
    """Of a `world/state`, 21 kB each, its place alone: a day of them whole fills the memory."""
    at, topic, body = row
    return (at, topic, {"place": with_me.where(body)}) if topic == "world/state" else row


def seconds_at(told, begin, end):
    """{place: seconds} by the newest `world/state`, held for 5 s at most: a gap in the record is nobody's."""
    out, last = collections.Counter(), None
    for at, topic, body in told:
        if topic != "world/state" or at >= end:
            continue
        if last and at > begin:
            out[last[1]] += min(at - max(last[0], begin), 5_000) / 1000
        last = at, body["place"]
    return out


def hours(found, told, spans):
    """[(when it began, {place: [seconds, thoughts, carried out, noted, carried out and no move]})]"""
    began, all_deeds, out = same.carried(told), same.news(found), []
    for first, last in spans:
        begin = first
        while last - begin >= HOUR // 2:
            end = min(begin + HOUR, last)
            places = {place: [seconds, 0, 0, 0, 0] for place, seconds in seconds_at(told, begin, end).items()}
            for step in found:
                if begin <= step["at"] < end and step["where"] in places:
                    places[step["where"]][1] += 1
            for n, kind, _, new in all_deeds:
                step = found[n]
                if new and begin <= step["at"] < end and step["where"] in places:
                    if kind == "a note":
                        places[step["where"]][3] += 1
                    elif kind != "a feeling that shows" and (step["id"], kind) in began:
                        places[step["where"]][2] += 1
                        places[step["where"]][4] += kind != "a move"
            out.append((begin, places))
            begin = end
    return out


def tell(old, new):
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE).strftime("%d %b, %H:%M")  # noqa: E731
    said = {}
    for place in with_me.KINDS:
        rows = [(name, at, places[place]) for name, each in (("today's", old), ("new", new)) for at, places in each if places.get(place, [0])[0] >= LEAST_S]
        print(f"\n**{place}**\n\n| build | from | minutes | thoughts an hour | carried out, new, an hour | of those no move | noted, new, an hour |\n|---|---|---:|---:|---:|---:|---:|")
        rate = lambda its, n: 3600 * its[n] / its[0]  # noqa: E731
        for name, at, its in rows:
            print(f"| {name} | {clock(at)} | {its[0] / 60:.0f} | {rate(its, 1):.0f} | {rate(its, 2):.1f} | {rate(its, 4):.1f} | {rate(its, 3):.1f} |")
        for n, half in enumerate(HALVES, 2):
            was, is_ = (sorted(rate(its, n) for name, _, its in rows if name == build) for build in ("today's", "new"))
            if len(was) < 3 or not is_:
                said[place, half] = "too few"
                print(f"- {half}: too few, {len(was)} hours of today's and {len(is_)} of the new one")
                continue
            middle = is_[len(is_) // 2]
            over = middle >= was[0]
            said[place, half] = ("held" if over else "MISSED") if len(is_) >= 3 else ("not under today's lowest" if over else "under today's lowest") + ", not shown to be the same or not"
            plain = {build: ", ".join(f"{its[n]} in {its[0] / 60:.0f} min" for name, _, its in rows if name == build) for build in ("today's", "new")}
            plain_old = plain["today's"]
            print(f"- {half}: **{said[place, half]}**, {middle:.1f} an hour; today's lowest {was[0]:.1f}, the middle {was[len(was) // 2]:.1f} · new: {plain['new']} · today's: {plain_old}")
    return said


def test():
    def build(first, every, notes, acts):
        """An hour with somebody in view from its first minute to the 50th, a thought each `every` s, of which each `notes`th notes and each `acts`th nods."""
        told = [placed((first + s * 1000, "world/state", {"people_in_view": int(s < 3000)})) for s in range(3600)]
        found = []
        for n, s in enumerate(range(0, 3600, every)):
            name, word = f"b{first}-{n}", "".join(chr(97 + int(digit)) for digit in str(first // 1000 + s))
            deeds = ([("a note", f"today: {word}q {word}w {word}e")] if n % notes == 0 else []) + ([("a move", word)] if n % acts == 0 else [])
            found.append({"id": name, "at": first + s * 1000, "where": "in the room" if s < 3000 else "nobody", "deeds": deeds})
            if n % acts == 0:
                told += [(first + s * 1000 + 1, "act/request", {"id": f"{name}-0", "from": "thought", "action": {"kind": "act", "what": word}}), (first + s * 1000 + 2, "act/progress", {"id": f"{name}-0", "status": "started"})]
        return found, told
    def day(*builds):
        found = [step for one, _ in builds for step in one]
        return found, sorted((row for _, two in builds for row in two), key=lambda row: row[0])
    old = [build(n * HOUR, 5, 20, 40) for n in range(3)]
    spans = [(n * HOUR, (n + 1) * HOUR) for n in range(3)]
    cut = [(0, 3 * HOUR)]
    # A quarter of the thoughts, as much comes of them: held. As many thoughts, half as much comes: missed.
    good, dull = [[build(n * HOUR, *how) for n in (3, 4, 5)] for how in ((20, 5, 10), (5, 40, 80))]
    after = [(3 * HOUR, 6 * HOUR)]
    for some, says in ((good, "held"), (dull, "MISSED")):
        found, told = day(*old, *some)
        said = tell(hours(found, told, cut), hours(found, told, after))
        assert {said["in the room", half] for half in HALVES} == {says} and said["nobody", "noted"] == "too few", said
        # One new hour shows nothing, whichever way it falls.
        found, told = day(*old, some[0])
        one = tell(hours(found, told, cut), hours(found, told, [(3 * HOUR, 4 * HOUR)]))["in the room", "noted"]
        assert one.endswith("not shown to be the same or not") and one.startswith("not under") == (says == "held"), one
    good = good[0]
    found, told = day(*old, good)
    assert len(hours(found, told, cut)) == 3 and [round(places["in the room"][0] / 60) for _, places in hours(found, told, spans)] == [50, 50, 50]
    assert set(tell(hours(found, told, spans[:2]), hours(found, told, [(3 * HOUR, 4 * HOUR)])).values()) == {"too few"}
    # Its nods are moves; a remark among them is told apart.
    found, told = old[0]
    told = told + [(9, "voice/line", {"ask": "v"}), (10, "mind/decision", {"cause": "moment", "cause_id": f"{found[1]['id']}-0", "said": True, "says": ["v"]})]
    found = [{**one, "deeds": one["deeds"] + [("a remark", "a cup of tea")]} if n == 1 else one for n, one in enumerate(found)]
    its = hours(found, sorted(told, key=lambda row: row[0]), spans[:1])[0][1]["in the room"]
    assert its[2] == 16 and its[4] == 1, its
    # A hole in the record is no time at a place.
    assert seconds_at([placed((at, "world/state", {})) for at in (0, 1_000, 600_000)], 0, HOUR) == {"nobody": 6}
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--record", nargs="+")
    given.add_argument("--bus", nargs="+")
    given.add_argument("--old", action="append", default=[])
    given.add_argument("--new", action="append", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()

    def span(text):
        first, last = text.split("/")
        ms = lambda clock: int(datetime.datetime.fromisoformat(clock).replace(tzinfo=with_me.ZONE).timestamp() * 1000)  # noqa: E731
        return ms(first), ms(last if " " in last else f"{first.split()[0]} {last}")
    old, new = [[span(one) for one in some] for some in (given.old, given.new)]
    every = old + new
    begin, end = min(first for first, _ in every), max(last for _, last in every)
    found = sorted({step["id"]: step for folder in given.record for step in same.steps(folder, begin - HOUR, end)}.values(), key=lambda step: step["at"])
    for first, last in every:
        if not any(first <= step["at"] < last for step in found):
            sys.exit(f"NOTHING READ from {datetime.datetime.fromtimestamp(first / 1000, with_me.ZONE):%d %b, %H:%M} on: is the record of the memory the lamp was on then among them?")
    rows = same.lost_remarks.real_talk
    rows.WANTED = ("world/state", "act/request", "act/progress", "mind/decision", "voice/line")
    told = sorted((placed(row) for name in given.bus for row in rows.rows(name) if begin <= row[0] < end + same.MINUTE), key=lambda row: row[0])
    # Print 4312 had none of today's hours in it: their recording wasn't among the files, and the table said "0 hours" as if there were none.
    for first, last in every:
        there = sum(seconds_at(told, first, last).values())
        if there * 2_000 < last - first:
            sys.exit(f"NOTHING READ from {datetime.datetime.fromtimestamp(first / 1000, with_me.ZONE):%d %b, %H:%M} on: `world/state` for {there / 60:.0f} of {(last - first) / 60_000:.0f} minutes. Is the bus of that time among the files?")
    was, is_ = hours(found, told, old), hours(found, told, new)
    # Under half an hour at a place an hour counts for none; that it was looked at is said.
    for name, each in (("today's", was), ("new", is_)):
        for at, places in each:
            print(f"{name}, from {datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE):%d %b, %H:%M}: " + ", ".join(f"{place} {its[0] / 60:.0f} min, {its[2]} carried out ({its[4]} no move), {its[3]} noted" for place, its in sorted(places.items())))
    return tell(was, is_)


if __name__ == "__main__":
    main()
