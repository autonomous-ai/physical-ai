"""How many thoughts are left, and how long does a find wait, if it waits for the next thought?

Replays one film's own events; asks no model. Brain Loop's idea for the quiet desk (#13470, 8299286591):
what asks something of the lamp begins a thought at once, as today; every other find waits for the next one,
and is told there with its own time. Nothing here decides how long: a thought begins by something that asks,
or when the thinking's own "again in" is over.

    python3 -I a_find_waits.py --test
    python3 -I a_find_waits.py EVENTS.json --now came,left,words,hand,laugh,fell,looks_on [--lot doing:7] [--full 12]

EVENTS.json, seconds from the film's start, no words in it:

    {"seconds": 2280,
     "thoughts": [{"at": 12.0, "long": 1.3, "again_min": 5}, ...],     again_min null where it said none
     "finds":    [{"at": 11.8, "kind": "thing", "began": true}, ...]}  false where it was only told along

Most finds begin no thought even today (158 of 230 at the quiet desk, tests-9674 8299605307), so one that began none there begins none here.
`--lot doing:7`: of those of that kind that began one, every seventh begins one at once all the same, drawn by lot, 200 draws. Which ones
it would be nobody knows before there's a count of them (8299615558), so what is told is the middle of the draws, and nine in ten of them.

`--full 12`: a thought begins as soon as twelve finds wait, those that began none today as well, as S+B's own `has_gathered_enough` has it
(Look-up, 8299837465). The program also begins one when what waits is too long to be told whole; no length is in the list, so that isn't counted here.

"Again in" goes as `waits.rs` has it on S+B, c68beb9899: a time once named stands until a thought begins behind it,
a later thought can only bring it nearer, one that says none goes by the minutes said before, and by 60 where there were none.

What it can't know: what a thought would have said that never was. It takes what the recorded thought before that
second said, and, as the other way to guess it, the middle of all that were said. Where the two are far apart, neither is a number.
"""

import json
import random
import statistics
import sys


def replay(film, asks_now, again, full=None):
    """`asks_now` says of a find whether it begins a thought. The thoughts' seconds, and for each find (kind, how long it waited or None if the film
    ended first, whether it asked)."""
    finds = sorted(film["finds"], key=lambda f: f["at"])
    longs = [t["long"] for t in film["thoughts"]]
    long = statistics.median(longs)
    free, due, minutes = 0.0, None, None
    begun, waits, i = [], [], 0
    while True:
        # What begins the next thought: the first find that asks, the time that it named itself, or as many finds as one is told whole.
        asks = next((f["at"] for f in finds[i:] if asks_now(f)), None)
        gathered = finds[i + full - 1]["at"] if full and len(finds) >= i + full else None
        starts = [s for s in (asks, due, gathered) if s is not None]
        if not starts:
            break
        at = max(min(starts), free)
        if at >= film["seconds"]:
            break
        waiting = []
        while i < len(finds) and finds[i]["at"] <= at:
            waiting.append(finds[i])
            i += 1
        begun.append(at)
        waits += [(f["kind"], at - f["at"], asks_now(f)) for f in waiting]
        free = at + long
        said = again(at)
        minutes = said if said is not None else minutes if minutes is not None else 60
        nearer = free + minutes * 60
        due = min(due, nearer) if due is not None and due > at else nearer
    waits += [(f["kind"], None, asks_now(f)) for f in finds[i:]]
    return begun, waits


def ways(film):
    """The two guesses at what a thought that never was would have said."""
    told = sorted(film["thoughts"], key=lambda t: t["at"])
    said = [t["again_min"] for t in told if t["again_min"] is not None]
    middle = statistics.median(said) if said else None

    def before(at):
        last = [t["again_min"] for t in told if t["at"] <= at + 0.001]
        return last[-1] if last else middle

    return {"as said before": before, "the middle": lambda _: middle}


def clock(seconds):
    return "-" if seconds is None else f"{int(seconds) // 60}:{int(seconds) % 60:02}"


def by_kind(now):
    return lambda find: find.get("began", True) and find["kind"] in now


def measured(film, begun, waits):
    """Thoughts · the longest stretch without one · finds that wait · their middle wait · the longest · never told."""
    edges = [0.0, *begun, film["seconds"]]
    late = [w for _, w, asks in waits if w is not None and not asks]
    return (
        len(begun),
        max(b - a for a, b in zip(edges, edges[1:])),
        len(late),
        statistics.median(late) if late else None,
        max(late) if late else None,
        sum(w is None for _, w, _ in waits),
    )


def row(name, film, got):
    thoughts, still, late, middle, most, never = got
    hour = thoughts / film["seconds"] * 3600
    print(f"| {name} | {thoughts:.0f} | {hour:.0f} | {clock(still)} | {late:.0f} | {clock(middle)} | {clock(most)} | {never:.0f} |")


def drawn(film, now, again, kind, every, full=None):
    """200 draws of every `every`th of `kind` that began a thought: each measure's middle, and the 5th and 95th of a hundred."""
    could = [n for n, f in enumerate(film["finds"]) if f["kind"] == kind and f.get("began", True)]
    lot, all_got = random.Random(1), []
    for _ in range(200):
        picked = {id(film["finds"][n]) for n in lot.sample(could, round(len(could) / every))}
        asks_now = lambda find: id(find) in picked or by_kind(now)(find)
        all_got.append(measured(film, *replay(film, asks_now, again, full)))
    columns = [sorted(x for x in column if x is not None) or [None] for column in zip(*all_got)]
    at = lambda part: [c[min(len(c) - 1, int(len(c) * part))] for c in columns]
    return at(0.5), at(0.05), at(0.95)


def main(path, now, lot=None, full=None):
    film = json.load(open(path))
    kinds = {f["kind"] for f in film["finds"]}
    if now - kinds:
        print("asks at once, but never came in this film:", ", ".join(sorted(now - kinds)))
    began = sum(f.get("began", True) for f in film["finds"])
    print(f"recorded: {len(film['thoughts'])} thoughts, {len(film['finds'])} finds, {began} of them began one, {clock(film['seconds'])}\n")
    if full:
        print(f"a thought also begins as soon as {full} finds wait\n")
    print("| | thoughts | an hour | longest without one | finds that wait | middle wait | longest | never told |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for guess, again in ways(film).items():
        row(f"today, nothing waits ({guess})", film, measured(film, *replay(film, by_kind(kinds), again, full)))
        row(f"**a find waits** ({guess})", film, measured(film, *replay(film, by_kind(now), again, full)))
        if lot:
            kind, every = lot.split(":")
            middle, low, high = drawn(film, now, again, kind, int(every), full)
            row(f"**and every {every}th `{kind}` at once**, middle of 200 draws ({guess})", film, middle)
            print(f"| *nine in ten of the draws* | {low[0]} to {high[0]} | | {clock(low[1])} to {clock(high[1])} | | {clock(low[3])} to {clock(high[3])} | {clock(low[4])} to {clock(high[4])} | |")


def test():
    thought = lambda at, again: {"at": at, "long": 2, "again_min": again}
    find = lambda at, kind: {"at": at, "kind": kind}
    film = {"seconds": 1200, "thoughts": [thought(10, 5), thought(100, None), thought(200, 5)],
            "finds": [find(10, "came"), find(100, "thing"), find(200, "thing")]}
    said = ways(film)["as said before"]
    # Nothing waits: each find begins one, and 5 minutes behind the first, and so on, it looks up by itself.
    begun, waits = replay(film, by_kind({"came", "thing"}), said)
    assert begun[:4] == [10, 100, 200, 312] and all(w == 0 for _, w, _ in waits), begun
    # A thing waits for the time that the first one named: 10 + 2 + 300.
    begun, waits = replay(film, by_kind({"came"}), said)
    assert begun[:3] == [10, 312, 614], begun
    assert waits == [("came", 0, True), ("thing", 212, False), ("thing", 112, False)], waits
    assert measured(film, begun, waits)[1:] == (302, 2, 162, 212, 0), measured(film, begun, waits)
    # One that asks brings along what was waiting, and doesn't put off the time that was named.
    film["finds"].append(find(250, "came"))
    begun, waits = replay(film, by_kind({"came"}), said)
    assert begun[:3] == [10, 250, 312], begun
    assert ("thing", 150, False) in waits and ("thing", 50, False) in waits, waits
    # One that asks while a thought is on begins the next as soon as that is over.
    film["finds"].append(find(251, "came"))
    begun, waits = replay(film, by_kind({"came"}), said)
    assert begun[:3] == [10, 250, 252], begun
    # What comes behind the last thought is never told, and is counted as that.
    short = {"seconds": 60, "thoughts": [thought(10, 5)], "finds": [find(10, "came"), find(50, "thing")]}
    assert replay(short, by_kind({"came"}), ways(short)["as said before"])[1][-1] == ("thing", None, False)
    # One that began none today begins none here, also where its kind asks.
    film["finds"][1]["began"] = False
    begun, _ = replay(film, by_kind({"came", "thing"}), said)
    assert begun[:3] == [10, 200, 250], begun
    # One of the one that is left, by lot: always that one.
    assert drawn(film, {"came"}, said, "thing", 1)[0][0] == len(begun), drawn(film, {"came"}, said, "thing", 1)
    # Three that wait are as many as one is told: it begins at the third, and the time it had named stands.
    many = {"seconds": 400, "thoughts": [thought(10, 5)],
            "finds": [find(10, "came")] + [dict(find(at, "thing"), began=False) for at in (50, 60, 70, 80)]}
    begun, waits = replay(many, by_kind({"came"}), ways(many)["as said before"], 3)
    assert begun == [10, 70, 312] and waits[1:4] == [("thing", 20, False), ("thing", 10, False), ("thing", 0, False)], (begun, waits)
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) in (4, 6, 8) and set(sys.argv[2::2]) <= {"--now", "--lot", "--full"} and "--now" in sys.argv[2::2]:
        given = dict(zip(sys.argv[2::2], sys.argv[3::2]))
        full = given.get("--full")
        main(sys.argv[1], set(given["--now"].split(",")), given.get("--lot"), int(full) if full else None)
    else:
        sys.exit(__doc__)
