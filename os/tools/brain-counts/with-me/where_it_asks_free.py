#!/usr/bin/env python3
"""Where a thing is: Brain Loop's way (`where_it_asks.py`: only for another thing, or once that one has moved) left 38 questions of 70 in an hour, print 4670; wanted are 25. Only the head uses the answer, and it can't go there while the
lamp lies folded, or while a talk is open or the lamp speaks (Mirror PM and Moves on #13331, 31 December). How many are left if such a question waits until the head is free? No model is asked, and no word of anybody's is printed.

    python3 -B where_it_asks_free.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" --bus FILE...     RECORD: the thinking's day, FILE: the bus's `world/state`, packed or not
    python3 -B where_it_asks_free.py --test

One question waits at most, for the thing named last: named otherwise meanwhile it's asked for that one alone, and let go of it isn't asked at all. Where the world says nothing of the last five seconds it is asked, as today.
**Bar, set before any run, Brain Loop's own: at most 25 an hour.** How long those that waited had to is shown: the head was with somebody or lay meanwhile, so nobody missed a look. What it can't show: somebody called or heard has the head too, and counts as free here."""
import argparse, collections, pathlib, statistics, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "where-a-thing-is")]
import re  # noqa: E402
import where_it_asks  # noqa: E402
import who_needs_it  # noqa: E402
from who_needs_it import FREE, LIES, STALE_MS, TALKS, UNKNOWN  # noqa: E402


def wishes(each):
    """[(ms, `other`, `moved` or `none`)]: when a question is wanted by `where_it_asks.counted`, and when the thing is let go of."""
    out, held = [], None
    for ms, text in each:
        changed, attending = where_it_asks.line(text, "changed"), where_it_asks.line(text, "attending")
        if attending is not None:
            to, _, which = attending.partition(",")
            to, which = to.strip().lower(), which.strip()
            if to == "thing":
                if which != held:
                    out.append((ms, "other"))
                held = which
            elif to != "still":
                if held is not None:
                    out.append((ms, "none"))
                held = None
        elif changed is not None and held is not None and changed.lower().startswith("yes") and re.match(r"(moved|gone|new)\b", (where_it_asks.line(text, "thing") or "").lower()):
            out.append((ms, "moved"))
    return out


def count(wanted, states, until):
    """(asked at once, [ms waited] of those asked later, how many never)"""
    steps = sorted([(ms, 1, what) for ms, what in wanted] + [(ms, 0, how) for ms, how, *_ in states if ms <= until], key=lambda one: one[:2])
    at_once, waited, never, waits, how, how_ms = 0, [], 0, None, UNKNOWN, 0
    for ms, is_wish, what in steps:
        if not is_wish:
            how, how_ms = what, ms
            if waits is not None and how in (FREE, UNKNOWN):
                waited.append(ms - waits)
                waits = None
            continue
        if waits is not None:
            # It waits on for the new one, or for the same that has moved: the one before is never asked.
            never += 1
        waits = None
        if what == "none":
            continue
        if how in (LIES, TALKS) and ms - how_ms <= STALE_MS:
            waits = ms
        else:
            at_once += 1
    return at_once, waited, never + (waits is not None)


def shares(states):
    """How it was, in seconds; a state stands till the next one, five seconds at the most."""
    out = collections.Counter()
    for (ms, how, *_), after in zip(states, states[1:]):
        out[how] += min(after[0] - ms, STALE_MS) / 1_000
    return out


def tell(each, states, since, until):
    states = sorted(one for one in states if since <= one[0] < until)
    if not each or not states:
        return "NOT COUNTED: no answers, or no world, in that time"
    hours, wanted = (until - since) / 3_600_000, wishes(each)
    asks = sum(what != "none" for _, what in wanted)
    at_once, waited, never = count(wanted, states, until)
    left = at_once + len(waited)
    assert left + never == asks
    known = shares(states)
    print("| how the lamp was | minutes |\n|---|---:|" + "".join(f"\n| {how} | {known[how] / 60:.0f} |" for how in (LIES, TALKS, FREE, UNKNOWN)))
    print(f"\n| | in that time |\n|---|---:|\n| wanted by Brain Loop's way | {asks} |\n| asked at once, the head is free | {at_once} |\n| asked later, once it is | {len(waited)} |\n| never, as it had named another or let go by then | {never} |\n| **left** | **{left}** |")
    if waited:
        print(f"\nwaited: {statistics.median(waited) / 1_000:.0f} s in the middle, {max(waited) / 1_000:.0f} s the longest")
    verdict = "HELD" if left / hours <= where_it_asks.BAR else "MISSED"
    print(f"\n**{verdict}**: {left / hours:.0f} an hour, at most {where_it_asks.BAR}")
    return verdict, left


def test():
    thought = lambda which: f"seeing: x\nthought: x\nattending: {which}\nactions: none"  # noqa: E731
    look = lambda thing: f"changed: yes\nthing: {thing}\nwho: no\nseen: x"  # noqa: E731
    each = [(5_000, thought("thing, the mug")), (15_000, thought("thing, the photo")), (20_000, thought("still")), (25_000, look("moved, the photo")), (50_000, look("moved, the photo")),
            (62_000, thought("thing, the cup")), (65_000, thought("person, somebody")), (80_000, thought("thing, the cup")), (81_000, look("no"))]
    assert [what for _, what in wishes(each)] == ["other", "other", "moved", "moved", "other", "none", "other"]
    # Lies till 40 s, is free till 60, talks till 90 and is free from then on.
    states = [(s * 1_000, LIES if s < 40 else FREE if s < 60 else TALKS if s < 90 else FREE, (None, False), None) for s in range(100)]
    # The mug, the photo and the photo moved wait as one; 50 s at once; the cup let go of; the cup again waits for the talk's end.
    assert count(wishes(each), states, 100_000) == (1, [15_000, 10_000], 3), count(wishes(each), states, 100_000)
    assert tell(each, states, 0, 100_000) == ("MISSED", 3) and tell(each, states, 0, 3_600_000) == ("HELD", 3)
    assert count(wishes(each), [], 100_000) == (6, [], 0) and tell([], states, 0, 1).startswith("NOT")
    # As many as Brain Loop's own count wants.
    got = where_it_asks.counted(each)
    assert got["another thing"] + got["it moved"] == 6
    print("test: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("record", nargs="?")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until")
    ask.add_argument("--bus", nargs="+")
    ask.add_argument("--test", action="store_true")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not (ask.record and ask.since and ask.until and ask.bus):
        raise SystemExit("which records, and from when to when?")
    since, until = where_it_asks.moment_of(ask.since), where_it_asks.moment_of(ask.until)
    states = []
    for name in ask.bus:
        with who_needs_it.opened(name) as lines:
            try:
                states += who_needs_it.told(lines)
            except (EOFError, OSError) as why:
                print(f"a file breaks off: {type(why).__name__}", file=sys.stderr)
    found = tell(where_it_asks.answers(ask.record, since, until), states, since, until)
    if isinstance(found, str):
        sys.exit(found)


if __name__ == "__main__":
    main()
