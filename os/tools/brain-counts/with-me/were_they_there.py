#!/usr/bin/env python3
"""A skill held as others were talking was let go 14 times in an hour as "they went before there was room for it" (print 1124-t-what-became-of-a-pick, #13331). Did anybody go, or was nobody there for the lamp as it was held?
Without a model, nothing is written; it prints the names of skills and numbers.

    python3 -B were_they_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM --bus BUS...        BUS: act/progress and world/state
    python3 -B were_they_there.py --test

For each skill run of the thinking's own that ended with `others_are_talking`, what `world/state` said last before it: nobody here, by the same two fields as `pai-thought` (`here.someone` false and `people_in_view` 0). With somebody here: after how many seconds
it first said nobody. No word of the world within `STALE` before it: not known, and not counted either way.

**What decides, set on 31 December, 11:33, before any run:** nobody here already at more than half of those known: nobody went, and the reason it's let go for isn't true. Somebody here at more than half, and gone within a minute: they do go, and the
reason stands. Else neither. Under ten known: no verdict."""
import argparse, bisect, collections, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "restless"))
import real_talk  # noqa: E402
from with_me import ZONE  # noqa: E402

STALE, SOON = 3_000, 60_000


def read(files, since, until):
    """[(at, skill)] of the held, each run once, and [(at, nobody here)] of the world, both by time."""
    real_talk.WANTED = ("act/progress", "world/state")
    held, world, seen = [], [], set()
    for name in files:
        for at, topic, body in real_talk.rows(name):
            if not since - STALE <= at < until + SOON:
                continue
            if topic == "world/state":
                someone = (body.get("here") or {}).get("someone")
                if someone is not None:
                    world.append((at, someone is False and not body.get("people_in_view")))
            elif since <= at < until and body.get("kind") == "skill" and body.get("why") == "others_are_talking" and "-fits-" in str(body.get("id")) and body["id"] not in seen:
                seen.add(body["id"])
                held.append((at, body.get("what")))
    return sorted(held), sorted(world)


def show(held, world):
    times, out = [at for at, _ in world], collections.Counter()
    for at, skill in held:
        last = bisect.bisect_right(times, at) - 1
        if last < 0 or at - times[last] > STALE:
            out[skill, "not known"] += 1
        elif world[last][1]:
            out[skill, "nobody here already"] += 1
        else:
            gone = next((when - at for when, nobody in world[last + 1:] if nobody), None)
            out[skill, "somebody here, gone within a minute" if gone is not None and gone <= SOON else "somebody here, and stayed"] += 1
    print("| the skill | as it was held | times |\n|---|---|---:|")
    for (skill, how), n in sorted(out.items(), key=lambda one: (str(one[0][0]), -one[1])):
        print(f"| {skill} | {how} | {n} |")
    many = lambda how: sum(n for (_, one), n in out.items() if one == how)  # noqa: E731
    known = sum(out.values()) - many("not known")
    if known < 10:
        said = "NO VERDICT, under ten known"
    elif 2 * many("nobody here already") > known:
        said = "NOBODY WENT: nobody was here already"
    elif 2 * many("somebody here, gone within a minute") > known:
        said = "THEY DO GO"
    else:
        said = "NEITHER"
    print(f"\nheld {sum(out.values())}, known {known}. {said}")
    return said


def test():
    import json, tempfile  # noqa: E401
    row = lambda at, topic, body: json.dumps({"t": topic, "at": at, "b": body})  # noqa: E731
    world = lambda at, someone, people: row(at, "world/state", {"here": {"someone": someone}, "people_in_view": people})  # noqa: E731
    end = lambda at, n, why="others_are_talking": row(at, "act/progress", {"id": f"r-{n}-fits-0", "kind": "skill", "what": "a", "status": "stopped", "why": why})  # noqa: E731
    # Nobody here; told twice, it's one; ended for something else, it's none; somebody across the room is somebody; the last has no word of the world near it.
    lines = [world(10_000, False, 0), end(10_500, 1), end(10_600, 1), end(10_700, 2, "their_turn"), world(20_000, False, 2), end(20_500, 3), world(30_000, True, 0), end(30_500, 4), world(200_000, False, 0), end(300_000, 5)]
    with tempfile.TemporaryDirectory() as folder:
        bus = pathlib.Path(folder, "bus.jsonl")
        bus.write_text("\n".join(lines))
        held, said = read([str(bus)], 0, 400_000)
    assert [at for at, _ in held] == [10_500, 20_500, 30_500, 300_000], held
    assert [nobody for _, nobody in said] == [True, False, False, True], said
    assert show(held, said) == "NO VERDICT, under ten known"
    runs = [(at * 1_000, "a") for at in range(0, 1_000, 100)]
    of = lambda nobody, later: sorted([(at, nobody) for at, _ in runs] + [(at + 30_000, later) for at, _ in runs])  # noqa: E731
    assert show(runs, of(True, True)) == "NOBODY WENT: nobody was here already"
    assert show(runs, of(False, True)) == "THEY DO GO" and show(runs, of(False, False)) == "NEITHER"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    show(*read(given.bus, ms(given.begin), ms(given.to)))


if __name__ == "__main__":
    main()
