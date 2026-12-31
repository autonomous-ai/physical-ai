#!/usr/bin/env python3
"""Where a thing is, is no longer asked while the head couldn't go there: the lamp lies, a talk is open, or it speaks (`75e2774dce`, `View::has_its_head`). Is the place there in time once the head is free? The PM's condition for keeping it (8247971298 on #13331,
31 December): how often the head was free and had no place yet, and for how long. From the bus's `world/state` alone. No model is asked and nothing is written; it prints counts and seconds, no word, name or place.

    python3 -B -I free_and_no_place.py --day 2026-12-31 --from 17:00 --to 18:10 FILE...      FILE: the bus's `world/state`, packed or not
    python3 -B -I free_and_no_place.py --test

*Waited*: the head has just got free, and what the lamp attends to is a thing with no place: what the new way brings. *Named while free*: a thought has just named it, as before the change too, so this is what is usual. For each, until the first place of that thing:
- **came**, and after how many seconds; the world is told once a second, so up to one second is the clock's own.
- **no place while free**: it was let go, another was named, or the head was taken again before one came. Also a thing that isn't in the picture, which has no place at all: so this row is only to be held against the other one.

**Bars, before any run,** for ten that waited and more: of those that got a place 9 of 10 within 3 s · and those without one no larger a part than of those named while free, ten in a hundred more at the most. Fewer than ten, or none named while free to compare with: no verdict, the numbers alone."""
import argparse, datetime, json, pathlib, statistics, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from who_needs_it import FREE, LIES, STALE_MS, TALKS, ZONE, opened, told  # noqa: E402

WAITED, NAMED = "waited", "named while free"
ENOUGH, WITHIN_MS = 10, 3_000


def episodes(states):
    """[(which, when, ms until its place came or None, ms it was free without one)]"""
    out, open_one, before = [], None, None
    for ms, how, (step, thing), where in sorted(states, key=lambda one: one[0]):
        gap = before is not None and ms - before[0] > STALE_MS
        if open_one and (gap or how != FREE or not thing or step != open_one[2]):
            # Taken away before any place came. Behind a hole in the record nobody knows.
            if not gap:
                out.append((open_one[0], open_one[1], None, ms - open_one[1]))
            open_one = None
        if open_one and where:
            out.append((open_one[0], open_one[1], ms - open_one[1], ms - open_one[1]))
            open_one = None
        elif not open_one and before and not gap and how == FREE and thing and not where:
            if before[1] in (LIES, TALKS):
                open_one = (WAITED, ms, step)
            elif before[1] == FREE and before[2] != step:
                open_one = (NAMED, ms, step)
        elif not open_one and before and not gap and how == FREE and thing and where and before[1] in (LIES, TALKS):
            # Known already as the head got free.
            out.append((WAITED, ms, 0, 0))
        before = (ms, how, step)
    return out


def tell(found):
    print("| | how many | came | after, in the middle | the longest | within 3 s | no place while free | those were free for, in the middle |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    got = {}
    for which in (WAITED, NAMED):
        mine = [one for one in found if one[0] == which]
        came = [one[2] for one in mine if one[2] is not None]
        without = [one[3] for one in mine if one[2] is None]
        got[which] = len(mine), len(came), sum(ms <= WITHIN_MS for ms in came), len(without)
        middle = lambda all_ms: f"{statistics.median(all_ms) / 1_000:.1f} s" if all_ms else "–"  # noqa: E731
        print(f"| {which} | {len(mine)} | {len(came)} | {middle(came)} | {max(came) / 1_000:.1f} s | " if came else f"| {which} | {len(mine)} | 0 | – | – | ", end="")
        print(f"{got[which][2]} | {len(without)} | {middle(without)} |")
    known = sum(one[0] == WAITED and one[2] == 0 for one in found)
    late = [one for one in found if one[0] == WAITED and one[2] is not None and one[2] > WITHIN_MS]
    print(f"\nof those that waited the place was known already {known} times" + "".join(f"\n- later than 3 s: {datetime.datetime.fromtimestamp(one[1] / 1_000, ZONE):%H:%M:%S}, {one[2] / 1_000:.1f} s" for one in late))
    (many, came, soon, none), (usual, _, _, usual_none) = got[WAITED], got[NAMED]
    if many < ENOUGH or not usual:
        word = "NO VERDICT"
    else:
        word = "HELD" if came and 10 * soon >= 9 * came and none / many <= usual_none / usual + 0.1 else "MISSED"
    print(f"\n**{word}**")
    return word


def test():
    def at(second, how, step="s-1", where=None, thing=True):
        return second * 1_000, how, (step, thing), where
    here = (0.5, 0.5)
    rows = [at(0, LIES), at(1, LIES), at(2, FREE), at(3, FREE), at(4, FREE, where=here), at(5, FREE, where=here), at(6, FREE, "s-2"), at(7, FREE, "s-2", here), at(8, TALKS, "s-2", here), at(9, FREE, "s-2", here),
            at(10, TALKS, "s-3"), at(11, FREE, "s-3"), at(15, FREE, "s-3"), at(16, TALKS, "s-3"), at(17, FREE, "s-3"), at(40, FREE, "s-3"), at(41, FREE, "s-4"), at(42, FREE, "s-4", thing=False)]
    got = episodes(rows)
    assert [(which, ms, wait) for which, ms, wait, _ in got] == [(WAITED, 2_000, 2_000), (NAMED, 6_000, 1_000), (WAITED, 9_000, 0), (WAITED, 11_000, None), (NAMED, 41_000, None)], got
    assert got[3][3] == 5_000 and tell(got) == "NO VERDICT"
    named = [(NAMED, 0, 1_000, 1_000)] * 10
    assert tell([(WAITED, 0, 2_000, 2_000)] * 10 + named) == "HELD" and tell([(WAITED, 0, 2_000, 2_000)] * 8 + [(WAITED, 0, 4_000, 4_000)] * 2 + named) == "MISSED"
    assert tell([(WAITED, 0, 2_000, 2_000)] * 8 + [(WAITED, 0, None, 9_000)] * 2 + named) == "MISSED" and tell([(WAITED, 0, None, 9_000)] * 10 + named) == "MISSED" and tell([]) == "NO VERDICT"
    line = json.dumps({"t": "world/state", "at": 5, "b": {"self": {"posture": {"stand": "folded"}}, "signals": {"mind": {"attends": {"step": "s-1", "to": "thing"}}}}})
    assert list(told([line])) == [(5, LIES, ("s-1", True), None)]
    print("\ntest: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="begin")
    ask.add_argument("--to", dest="end")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("files", nargs="*")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not (ask.files and ask.day and ask.begin and ask.end):
        raise SystemExit("which record, and from when to when?")
    begin, end = (datetime.datetime.strptime(f"{ask.day} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000 for text in (ask.begin, ask.end))
    states = []
    for name in ask.files:
        with opened(name) as lines:
            try:
                states += [one for one in told(lines) if begin <= one[0] < end]
            except (EOFError, OSError) as why:
                print(f"a file breaks off: {type(why).__name__}", file=sys.stderr)
    if not states:
        raise SystemExit("NOT COUNTED: no world in that time")
    tell(episodes(states))


if __name__ == "__main__":
    main()
