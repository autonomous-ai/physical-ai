#!/usr/bin/env python3
"""Why the world began a visit, and did it stand? From a day's `world/state`: at the desk it began 108 in 19 minutes with three or four people there (#13122, 29 Dec). No model, no name, no word.

    why_a_visit.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with world/state
    why_a_visit.py --test

As it began, by the state before:
- *told apart*: the same number of a face was in view under another visit, and is told as somebody else from now on
- *one had gone*: a face came, and just one visit of the last minute (`STAY`) wasn't in view. The world takes a face for that one only if it is the one new face, and `pai-world` knows of nothing against it
- *several had gone*: a face came, and two or more weren't in view: it can't tell which, and guesses none
- *nobody had gone*: a face came, and everybody of the last minute was in view: somebody more
Did it stand?
- *put right*: the same number goes over to a visit that began before it. After how long stands beside it
- *a glance*: seen for under `GLANCE` seconds in all, and no more
- *stands*: the rest, and those are what a greeting, "how long you've been here" and "the first time" go wrong by

Bar, set before the run, over ten that stand and more: **the reason behind more than half of those that stand is what is mended first.** If most aren't standing, the visit is right after a moment, and whoever reads it has to wait for that:
that is said, and nothing is built here.
"""
import argparse, collections, datetime, pathlib, statistics, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

WORLD, GLANCE = "world/state", 3_000
STAY = 60_000        # ms, `STAY_US` of the world
WHY = ("told apart", "one had gone", "several had gone", "nobody had gone")


def count(rows):
    """Of each visit: why it began, whether it stood, how long it was seen, and how long until it was put right."""
    visits, now, at_before = {}, {}, None
    for at, body in rows:
        people = {}
        for one in body.get("people") or []:
            n, visit = (one.get("face") or {}).get("n"), (one.get("visit") or {}).get("id")
            if n is not None and visit:
                people[n] = visit
        there = set(people.values())
        for n, visit in people.items():
            if visit not in visits:
                gone = [other for other, had in visits.items() if other not in there and at - had["last"] <= STAY and not had["right after"]]
                why = "told apart" if n in now else WHY[1] if len(gone) == 1 else WHY[2] if gone else WHY[3]
                visits[visit] = {"why": why, "first": at, "last": at, "seen": 0, "right after": None}
            was = now.get(n)
            if was and was != visit and visits[visit]["first"] < visits[was]["first"] and was not in there:
                visits[was]["right after"] = max(at - visits[was]["first"], 1)
        for visit in there:
            had = visits[visit]
            if at_before is not None and had["last"] == at_before:
                had["seen"] += min(at - at_before, 2_000)
            had["last"] = at
        now, at_before = people, at
    return visits


def fate(had):
    return "put right" if had["right after"] else "a glance" if had["seen"] < GLANCE else "stands"


def show(visits):
    print("| a visit began, as | times | put right | after, in the middle | a glance | stands |\n|---|---:|---:|---:|---:|---:|")
    stands = collections.Counter()
    for why in WHY:
        its = [had for had in visits.values() if had["why"] == why]
        fates = collections.Counter(fate(had) for had in its)
        stands[why] = fates["stands"]
        after = [had["right after"] / 1000 for had in its if had["right after"]]
        print(f"| {why} | {len(its)} | {fates['put right']} | {f'{statistics.median(after):.1f} s' if after else '-'} | {fates['a glance']} | {fates['stands']} |")
    every, (most, n) = sum(stands.values()), stands.most_common(1)[0]
    print(f"\n- {len(visits)} visits, {every} stand · " + ("too few to say" if every < 10 else f"more than half of these: **{most}**, {n}" if n * 2 > every else f"no reason is behind more than half; the most: {most}, {n}"))


def test():
    def state(*people):
        return {"people": [{"face": {"n": n}, "visit": {"id": visit}} for n, visit in people]}
    s, rows = 1000, []

    def for_a_while(since, until, *people):
        rows.extend((at * s, state(*people)) for at in range(since, until))
    for_a_while(0, 10, (1, "a"), (2, "b"))
    for_a_while(10, 12, (2, "b"))
    for_a_while(12, 14, (3, "c"), (2, "b"))         # one had gone: a face comes, and is somebody new
    for_a_while(14, 20, (3, "a"), (2, "b"))         # put right
    for_a_while(20, 22)
    for_a_while(22, 30, (4, "d"))                   # two had gone
    for_a_while(30, 40, (4, "e"))                   # told apart
    for_a_while(40, 41, (4, "e"), (5, "f"))         # a and b and d are out of view: several
    visits = count(rows)
    assert {visit: (had["why"], fate(had)) for visit, had in visits.items()} == {
        "a": ("nobody had gone", "stands"), "b": ("nobody had gone", "stands"), "c": ("one had gone", "put right"), "d": ("several had gone", "stands"), "e": ("told apart", "stands"), "f": ("several had gone", "a glance")}, visits
    assert visits["c"]["right after"] == 2 * s
    show(visits)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ot.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    rows = sorted(((one[0], one[2]) for name in args.files for one in ot.messages(name, (WORLD,)) if one[1] == WORLD and ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    show(count(rows))


if __name__ == "__main__":
    main()
