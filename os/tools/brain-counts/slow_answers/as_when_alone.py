#!/usr/bin/env python3
"""While others talk most answers come late. Which part of the way, were it no longer than it usually is with nobody else talking, would bring the most of them under 4 s?

    python3 -B as_when_alone.py [--from HH:MM] [--to HH:MM] RUN...        RUN as among.py reads it: the record alone is enough, no journal, no model
    python3 -B as_when_alone.py --test

The parts are among.py's. A part's usual length is its middle in the answers of the same record beside which nobody else talked; a part that is shorter already stays as it is.
Three tables: each part by itself, which to take first (each time the one that helps most beside those before it), and in which part each late answer lost the most. It prints counts, times and the ends of line ids, no words and no clocks.
A part that ends sooner may let the next one begin sooner, or have it wait all the longer: so it says where the time is, and not what a mend brings."""
import argparse
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among
import slow

LATE = slow.SLOW_MS


def usual(alone):
    return {part: slow.middle([one[part] for one in alone]) for part in among.PARTS}


def held(one, parts, by):
    """The whole wait, had these parts been no longer than usual."""
    return one["all"] - sum(max(0, one[part] - by[part]) for part in parts)


def late(some, parts, by):
    return sum(held(one, parts, by) > LATE for one in some)


def in_turn(some, by):
    """Each time the part that leaves the fewest late, and of two alike the one that takes more time."""
    taken, out = [], []
    while len(taken) < len(among.PARTS):
        left = [part for part in among.PARTS if part not in taken]
        best = min(left, key=lambda part: (late(some, [*taken, part], by), sum(held(one, [*taken, part], by) for one in some)))
        before, taken = late(some, taken, by), [*taken, best]
        now = late(some, taken, by)
        out.append((best, now))
        if now == before or not now:
            break
    return out


def tell(name, some, by):
    times, s = [one["all"] for one in some], lambda ms: f"{ms / 1000:.1f}"
    slow_ = [one for one in some if one["all"] > LATE]
    out = [f"## {name}: {len(some)} answers, the middle {s(slow.middle(times))} s, nine in ten {s(slow.middle(times, 0.9))} s, over 4 s: {len(slow_)}", "",
           "| no longer than usual | usual, ms | middle, s | nine in ten | over 4 s | enough by itself |", "|---|---:|---:|---:|---:|---:|"]
    for part in among.PARTS:
        then = [held(one, [part], by) for one in some]
        out.append(f"| {part} | {by[part]:.0f} | {s(slow.middle(then))} | {s(slow.middle(then, 0.9))} | {late(some, [part], by)} | {len(slow_) - late(some, [part], by)} |")
    out.append(f"| all of them | | {s(slow.middle([held(one, among.PARTS, by) for one in some]))} | {s(slow.middle([held(one, among.PARTS, by) for one in some], 0.9))} | {late(some, among.PARTS, by)} | |")
    out += ["", "one behind the other: " + ", ".join(f"{part} -> {left}" for part, left in in_turn(some, by)), ""]
    most = collections.defaultdict(list)
    for one in slow_:
        part = max(among.PARTS, key=lambda part: one[part] - by[part])
        most[part].append((one[part] - by[part], one))
    out += ["| lost the most in | late answers | of these another voice in their own line | seconds lost there | the longest |", "|---|---:|---:|---:|---|"]
    for part, rows in sorted(most.items(), key=lambda had: -len(had[1])):
        rows.sort(key=lambda row: -row[0])
        out.append(f"| {part} | {len(rows)} | {sum(bool(one['other']) for _, one in rows)} | {s(sum(ms for ms, _ in rows))} | " + ", ".join(f"`{one['line'][-14:]}` {s(ms)}" for ms, one in rows[:6]) + " |")
    return out + [""]


def test():
    row = lambda line, other=None, **parts: {"line": line, "other": other, **{part: parts.get(part.replace(" ", "_").replace("?", "").replace(",", ""), 0) for part in among.PARTS}}
    whole = lambda one: {**one, "all": sum(one[part] for part in among.PARTS)}
    alone = [whole(row("a", line_over=1000, words=500, voice=500)) for _ in range(3)]
    by = usual(alone)
    assert by["line over"] == 1000 and by["talk on"] == 0, by
    some = [whole(row("b", line_over=4000, words=500, voice=500)), whole(row("c", line_over=900, words=6000, voice=500)), whole(row("d", line_over=4000, words=4500, voice=500)), whole(row("e", line_over=1000))]
    assert late(some, [], by) == 3
    assert late(some, ["line over"], by) == 2 and late(some, ["words"], by) == 2 and late(some, ["voice"], by) == 3
    # A part that is shorter than usual is never made longer.
    assert held(some[1], ["line over"], by) == some[1]["all"]
    # "d" needs both, so neither is enough for it.
    assert late(some, ["line over", "words"], by) == 0
    assert [left for _, left in in_turn(some, by)] == [2, 0], in_turn(some, by)
    # The first of a list that brings nothing more ends it.
    assert in_turn(some[3:], by) == [("line over", 0)] or len(in_turn(some[3:], by)) == 1
    text = "\n".join(tell("test", some, by))
    assert "| line over | 1000 |" in text and "over 4 s: 3" in text, text
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print("\n".join(slow.missing(told, slow.WANTED)))
    said, _ = among.lay_out(told)
    its = among.another_lamps(told)
    said = [one for one in said if one["line"] not in its]
    alone, beside = [one for one in said if not one["among"]], [one for one in said if one["among"]]
    if len(alone) < 20:
        sys.exit(f"only {len(alone)} answers with nobody else talking: no usual length can be told from them")
    by = usual(alone)
    print("\n".join(tell("somebody else talked meanwhile", beside, by) if beside else ["nobody else talked beside any answer"]))
    print("\n".join(tell("the same, another voice in their own line", [one for one in beside if one["other"]], by)) if any(one["other"] for one in beside) else "")
    print("\n".join(tell("nobody else talked", alone, by)))


if __name__ == "__main__":
    main(sys.argv[1:])
