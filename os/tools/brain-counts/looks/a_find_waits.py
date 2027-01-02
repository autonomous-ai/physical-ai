"""How many thoughts are left, and how long does a find wait, if it waits for the next thought?

Replays one film's own events; asks no model. Brain Loop's idea for the quiet desk (#13470, 8299286591):
what asks something of the lamp begins a thought at once, as today; every other find waits for the next one,
and is told there with its own time. Nothing here decides how long: a thought begins by something that asks,
or when the thinking's own "again in" is over.

    python3 -I a_find_waits.py --test
    python3 -I a_find_waits.py EVENTS.json --now came,left,words,hand,laugh,fell,looks_on

EVENTS.json, seconds from the film's start, no words in it:

    {"seconds": 2280,
     "thoughts": [{"at": 12.0, "long": 1.3, "again_min": 5}, ...],     again_min null where it said none
     "finds":    [{"at": 11.8, "kind": "thing"}, ...]}                 each thing that began a thought, or was told in one

"Again in" goes as `waits.rs` has it on S+B, c68beb9899: a time once named stands until a thought begins behind it,
a later thought can only bring it nearer, one that says none goes by the minutes said before, and by 60 where there were none.

What it can't know: what a thought would have said that never was. It takes what the recorded thought before that
second said, and, as the other way to guess it, the middle of all that were said. Where the two are far apart, neither is a number.
"""

import json
import statistics
import sys


def replay(film, now, again):
    """The thoughts' seconds, and for each find (kind, how long it waited, or None if the film ended first)."""
    finds = sorted(film["finds"], key=lambda f: f["at"])
    longs = [t["long"] for t in film["thoughts"]]
    long = statistics.median(longs)
    free, due, minutes = 0.0, None, None
    waiting, begun, waits, i = [], [], [], 0
    while True:
        # What begins the next thought: the first find that asks, or the time that it named itself.
        asks = next((f["at"] for f in waiting if f["kind"] in now), None)
        if asks is None:
            asks = next((f["at"] for f in finds[i:] if f["kind"] in now), None)
        starts = [s for s in (asks, due) if s is not None]
        if not starts:
            break
        at = max(min(starts), free)
        if at >= film["seconds"]:
            break
        while i < len(finds) and finds[i]["at"] <= at:
            waiting.append(finds[i])
            i += 1
        begun.append(at)
        waits += [(f["kind"], at - f["at"]) for f in waiting]
        waiting = []
        free = at + long
        said = again(at)
        minutes = said if said is not None else minutes if minutes is not None else 60
        nearer = free + minutes * 60
        due = min(due, nearer) if due is not None and due > at else nearer
    waits += [(f["kind"], None) for f in waiting + finds[i:]]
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


def row(name, film, begun, waits, now):
    hours = film["seconds"] / 3600
    late = sorted(w for kind, w in waits if w is not None and kind not in now)
    never = sum(w is None for _, w in waits)
    middle = clock(statistics.median(late)) if late else "-"
    most = clock(late[-1]) if late else "-"
    print(f"| {name} | {len(begun)} | {len(begun) / hours:.0f} | {len(late)} | {middle} | {most} | {never} |")


def main(path, now):
    film = json.load(open(path))
    kinds = {f["kind"] for f in film["finds"]}
    unknown = now - kinds
    if unknown:
        print("asks at once, but never came in this film:", ", ".join(sorted(unknown)))
    print(f"recorded: {len(film['thoughts'])} thoughts, {len(film['finds'])} finds, {clock(film['seconds'])}\n")
    print("| | thoughts | an hour | finds that wait | middle wait | longest | never told |\n|---|---:|---:|---:|---:|---:|---:|")
    for guess, again in ways(film).items():
        row(f"today, nothing waits ({guess})", film, *replay(film, kinds, again), kinds)
        row(f"**a find waits** ({guess})", film, *replay(film, now, again), now)
    print("\n| waits, by kind (as said before) | times | middle | longest |\n|---|---:|---:|---:|")
    _, waits = replay(film, now, ways(film)["as said before"])
    for kind in sorted(kinds - now):
        each = sorted(w for k, w in waits if k == kind and w is not None)
        if each:
            print(f"| {kind} | {len(each)} | {clock(statistics.median(each))} | {clock(each[-1])} |")


def test():
    thought = lambda at, again: {"at": at, "long": 2, "again_min": again}
    find = lambda at, kind: {"at": at, "kind": kind}
    film = {"seconds": 1200, "thoughts": [thought(10, 5), thought(100, None), thought(200, 5)],
            "finds": [find(10, "came"), find(100, "thing"), find(200, "thing")]}
    said = ways(film)["as said before"]
    # Nothing waits: each find begins one, and 5 minutes behind the first, and so on, it looks up by itself.
    begun, waits = replay(film, {"came", "thing"}, said)
    assert begun[:4] == [10, 100, 200, 312] and all(w == 0 for _, w in waits), begun
    # A thing waits for the time that the first one named: 10 + 2 + 300.
    begun, waits = replay(film, {"came"}, said)
    assert begun[:3] == [10, 312, 614], begun
    assert waits == [("came", 0), ("thing", 212), ("thing", 112)], waits
    # One that asks brings along what was waiting, and doesn't put off the time that was named.
    film["finds"].append(find(250, "came"))
    begun, waits = replay(film, {"came"}, said)
    assert begun[:3] == [10, 250, 312], begun
    assert ("thing", 150) in waits and ("thing", 50) in waits, waits
    # One that asks while a thought is on begins the next as soon as that is over.
    film["finds"].append(find(251, "came"))
    begun, waits = replay(film, {"came"}, said)
    assert begun[:3] == [10, 250, 252], begun
    # What comes behind the last thought is never told, and is counted as that.
    short = {"seconds": 60, "thoughts": [thought(10, 5)], "finds": [find(10, "came"), find(50, "thing")]}
    assert replay(short, {"came"}, ways(short)["as said before"])[1][-1] == ("thing", None)
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 4 and sys.argv[2] == "--now":
        main(sys.argv[1], set(sys.argv[3].split(",")))
    else:
        sys.exit(__doc__)
