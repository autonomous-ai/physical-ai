#!/usr/bin/env python3
"""The mind says of a pause that whoever asked is done, somebody speaks on in the same line, and later it says that others follow. May the line end at that pause?

    python3 -B yes_kept.py [--from HH:MM] [--to HH:MM] RUN...        RUN as slow.py reads it
    python3 -B yes_kept.py --test

It prints counts, clocks, seconds and the ends of line ids: no word anybody said.

29 Dec, 18:00:53: done at 1.7 s, said at 2.6 with somebody else speaking by then, "others follow" at 4.6, and the line was over at 20.3. The ear drops a "finished" for a pause that is over. Kept, it would end the line at
"others follow"; but whatever the one who asked said more behind that pause would be cut off (#13122, 8183643008).

Every line settled as for the lamp in which a `finished: yes` was said of a pause and `others_follow` of a later moment. The newest such yes before the first `others_follow` counts, and only with sound in the line behind its pause.
Where theirs ended in truth is read from the line as it was cut in the end (`theirs`), a second question about all the words:
  same     it ended within 0.7 s of that pause: ending it there loses nothing
  more     it ended later: they had said more, and that would be lost
  sooner   it ended before that pause, so somebody else was in it already
  unknown  nothing was ever cut out, so the record can't say. Read those one by one
"Won": from `others_follow` to the line's end as it was told.

Bar, set before the first run: of the lines that say it (same, more, sooner), "more" at most 1 in 10, with ten of them at least. Fewer than ten: no word, and the lines are for reading."""
import argparse
import bisect
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED += ("call/pause",)
NEAR_MS, ENOUGH = 700, 10
WAYS = ("same", "more", "sooner", "unknown")


def lay_out(told):
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress", "call/pause") and body.get("at_us")]
    times = [at for at, _ in clocks]

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    lines = collections.defaultdict(lambda: {"yes": [], "follows": None, "theirs": False, "for_it": False, "end": None, "over": None, "sounds": []})
    for at, topic, body in told:
        name = body.get("line")
        if not name or topic not in ("hearing/line", "hearing/turn", "call/pause", "call/verdict"):
            continue
        line = lines[name]
        if topic == "hearing/turn":
            if body["state"] in ("speaking", "resumed", "goes_on"):
                line["sounds"].append(at)
        elif topic == "call/verdict":
            line["for_it"] |= bool(body.get("settled") and body["called"]["open"])
        elif topic == "call/pause":
            if body.get("theirs"):
                line["theirs"] |= body["finished"] == "yes"
            elif body["finished"] == "yes":
                line["yes"].append((at, body["until_us"]))
            if body.get("others_follow") and line["follows"] is None:
                line["follows"] = (at, body["until_us"])
        elif body.get("final") and line["over"] is None and body.get("sound"):
            line["over"], line["end"] = at, body["start_us"] + body["sound"]["for_ms"] * 1000
    out = []
    for name, line in lines.items():
        if not line["for_it"] or line["follows"] is None or line["over"] is None:
            continue
        knew, follows_us = line["follows"]
        yes = [(at, us) for at, us in line["yes"] if at <= knew and us < follows_us]
        if not yes:
            continue
        said, done_us = yes[-1]
        done = wall(done_us, said)
        on = [at for at in line["sounds"] if at > done + 200]
        if not on:
            continue
        behind = (line["end"] - done_us) / 1000
        way = "unknown" if not line["theirs"] else "more" if behind > NEAR_MS else "sooner" if behind < -NEAR_MS else "same"
        out.append({"line": name, "at": done, "said": said - done, "late": min(on) < said, "knew": knew - done, "way": way, "behind": behind, "won": line["over"] - knew})
    return sorted(out, key=lambda one: one["at"])


def tell(some):
    s = lambda ms: f"{ms / 1000:.1f}"
    count = collections.Counter(one["way"] for one in some)
    out = [f"{len(some)} lines for the lamp with a yes and a later \"others follow\"; in {sum(one['late'] for one in some)} somebody spoke before the yes was there", "", "| theirs ended | lines | won in the middle, s |", "|---|---:|---:|"]
    for way in WAYS:
        won = [one["won"] for one in some if one["way"] == way]
        out.append(f"| {way} | {len(won)} | {s(slow.middle(won)) if won else '-'} |")
    known = len(some) - count["unknown"]
    out += ["", f"no word: {known} lines say it, {ENOUGH} wanted" if known < ENOUGH else f"{'HELD' if 10 * count['more'] <= known else 'MISSED'}: they had said more in {count['more']} of {known}, at most 1 in 10", ""]
    for one in some:
        out.append(f"  {slow.clock(one['at'])}  {one['way']}: the yes {s(one['said'])} after the pause{', too late' if one['late'] else ''}, others follow {s(one['knew'])}, the line's sound went on {s(one['behind'])}, won {s(one['won'])}   {one['line'][-14:]}")
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print(tell(lay_out(told)))


def test():
    base = 1_798_000_000_000

    def line(name, t, ends, theirs=True, yes=True, follows=True, open_=True, on=2_300):
        """Asks until t + 1,700; the yes at 2,600; others follow at 4,600; the line's sound ends at `ends`, told at 9,500."""
        row = lambda at, topic, **body: (base + t + at, topic, {"line": name, **body})
        us = lambda at: (t + at) * 1000
        some = [row(at, "hearing/turn", state="resumed") for at in range(on, 9_000, 500)]
        some += [row(2_600, "call/pause", until_us=us(1_700), finished="yes", at_us=us(2_600))] if yes else []
        some += [row(4_600, "call/pause", until_us=us(3_550), finished="no", others_follow=True, at_us=us(4_600))] if follows else []
        some += [row(9_000, "call/pause", until_us=us(8_000), finished="yes", theirs=[0, 3], at_us=us(9_000))] if theirs else []
        return [*some, row(9_500, "hearing/line", final=True, start_us=us(0), words="w", sound={"for_ms": ends}), row(9_700, "call/verdict", settled=True, called={"open": open_}, at_us=us(9_700))]

    got = lay_out([*line("a", 10_000, 1_800), *line("b", 30_000, 3_000), *line("c", 50_000, 900), *line("d", 70_000, 8_500, theirs=False), *line("e", 90_000, 1_800, on=2_900),
                   # No yes; nobody said that others follow; not for the lamp.
                   *line("f", 110_000, 1_800, yes=False), *line("g", 130_000, 1_800, follows=False), *line("h", 150_000, 1_800, open_=False)])
    assert [(one["line"], one["way"], one["late"]) for one in got] == [("a", "same", True), ("b", "more", True), ("c", "sooner", True), ("d", "unknown", True), ("e", "same", False)], got
    assert (round(got[0]["said"]), round(got[0]["knew"]), round(got[0]["won"])) == (900, 2_900, 4_900), got[0]
    said = tell(got)
    assert "no word: 4 lines say it" in said and " w " not in said and tell([]), said
    assert "HELD: they had said more in 1 of 10" in tell([got[0]] * 9 + [got[1]]) and "MISSED: they had said more in 2 of 10" in tell([got[0]] * 8 + [got[1]] * 2)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
