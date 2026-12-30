#!/usr/bin/env python3
"""Whoever asked is done, and somebody else talks on in the same line: which step of cutting them out was missing?

    python3 -B talked_on_behind.py [--from HH:MM] [--to HH:MM] [--lines FILE] RUN...        as among.py beside it: hearing/line hearing/turn call/pause call/verdict name/heard act/progress mind/decision
    python3 -B talked_on_behind.py --test

29 December, 08:02 to 18:02: in 8 of the 18 answers that came later than 10 s the lamp knew their words, and listened to somebody else in the same line for 9 to 47 s (Mood 2, #13196, 8221443656).
`among.py` tells those: `talk on` is from the last pause before another voice was known to the line's last sound. Of each where that is 5 s and more, by `call/pause` and `hearing/line` until the line's last sound, the first that holds:
  by the voice alone   another voice was told by its number (`another_voice`), and nobody said that others follow: nothing cuts by that
  not asked            it was said that others follow, and nobody was asked whose the words are
  no answer in time    asked, and never told which words are theirs
  theirs, and not cut  told, and the line went on for 2 s and more behind it
  cut late             told, and the line was over within 2 s of it: each step was taken, only late; what took the time stands beside it
Beside it: whether the line opens with the call, whether the name was surely heard, and at which clock, as the ear was changed several times on that very day (`called_beside.rs`: 05:35, 05:44, 10:03, 18:58, 19:09, 20:10).
Set before any run: one of these in four and more is a piece, **if it isn't mended since.** For that the same over a day with today's ear, and only what stands there too is built. Clocks, times and ends of ids, no word."""
import argparse, collections, json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among, slow

LEAST, CUT = 5_000, 2_000
WHY = ("by the voice alone", "not asked", "no answer in time", "theirs, and not cut", "cut late")
slow.WANTED += ("name/heard",)


def steps(told, one):
    """Of one answer: since when each step was there, in ms behind the end of their own words."""
    done, last = one["at"], one["until"]
    first = {}
    note = lambda what, at: first.setdefault(what, at - done)
    names = []
    for at, topic, body in told:
        if topic == "name/heard" and one["from"] - 1_000 <= at - body["ago_ms"] <= last:
            names.append((at - body["ago_ms"], body["score"]))
        if body.get("line") != one["line"] or not one["from"] <= at <= last + CUT:
            continue
        if topic == "hearing/line" and not body.get("final"):
            if body.get("another_voice"):
                note("voice", at)
            if body.get("since_name") and body.get("words"):
                note("asked", at)
        elif topic == "call/pause":
            if body.get("others_follow"):
                note("follow", at)
            if body.get("theirs"):
                note("theirs", at)
    went_on = last - done - first["theirs"] if "theirs" in first else None
    if "theirs" in first:
        why = "theirs, and not cut" if went_on >= CUT else "cut late"
    elif "asked" in first:
        why = "no answer in time"
    else:
        why = "not asked" if "follow" in first else "by the voice alone"
    sure = [at for at, score in names if score >= 0.9]
    return {"why": why, "opens": bool(names) and min(at for at, _ in names) - one["from"] <= 1_500, "sure": bool(sure), **first}


def tell(told, only=None):
    said, _ = among.lay_out(told)
    some = [one for one in said if one["talk on"] >= LEAST and (only is None or one["line"] in only)]
    rows = [(one, steps(told, one)) for one in some]
    print(f"{len(some)} answers behind {LEAST / 1000:.0f} s and more of somebody else's talk in the same line, of {len([one for one in said if only is None or one['line'] in only])}\n")
    print("| their words ended | talked on, s | the step | the voice known | others follow | asked whose | theirs told | the line opens with the name · surely heard | line |\n|---|---:|---|---:|---:|---:|---:|---|---|")
    clock = lambda step, what: f"{step[what] / 1000:.1f}" if what in step else "–"
    for one, step in rows:
        print(f"| {slow.clock(one['at'])} | {one['talk on'] / 1000:.1f} | {step['why']} | " + " | ".join(clock(step, what) for what in ("voice", "follow", "asked", "theirs"))
              + f" | {'yes' if step['opens'] else 'no'} · {'yes' if step['sure'] else 'no'} | {one['line'][-8:]} |")
    return [step for _, step in rows]


def verdict(rows):
    many = collections.Counter(step["why"] for step in rows)
    pieces = [why for why in WHY if many[why] >= 4]
    says = f"A PIECE, if it isn't mended since: {' · '.join(pieces)}" if pieces else "NO PIECE: none in four and more"
    print("\n" + ", ".join(f"{why} {many[why]}" for why in WHY) + f"\n{says}")
    return says


def main(asked):
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--from", dest="since", default="00:00")
    args.add_argument("--to", dest="until", default="24:00")
    args.add_argument("--lines")
    args.add_argument("runs", nargs="+")
    given = args.parse_args(asked)
    rows = []
    for run in given.runs:
        told = [one for one in slow.rows(run) if given.since <= slow.clock(one[0])[-8:-3] < given.until]
        print(f"\n## {os.path.basename(run.rstrip('/'))}")
        rows += tell(sorted(told, key=lambda one: one[0]), among.lines_of(given.lines) if given.lines else None)
    verdict(rows)


def test():
    base = 1_798_000_000_000
    us = lambda ms: ms * 1000

    def one(name, at, *more, until=15_000, sure=0.95):
        """Asks from 1 s to 3 s and pauses there; somebody else talks on until 15 s, and the lamp answers."""
        row = lambda ms, topic, **body: (base + at + ms, topic, body)
        line = lambda ms, **body: row(ms, "hearing/line", line=name, start_us=us(at + 1_000), final=False, **body)
        said = {"voice": lambda ms: line(ms, words="w w w", another_voice=True, until_us=us(at + ms - 100)), "follow": lambda ms: row(ms, "call/pause", line=name, finished="no", others_follow=True, at_us=us(at + ms)),
                "asked": lambda ms: line(ms, words="w w w", since_name=True, until_us=us(at + ms - 100)), "theirs": lambda ms: row(ms, "call/pause", line=name, finished="yes", theirs=[0, 2], at_us=us(at + ms))}
        return [row(1_300, "name/heard", score=sure, ago_ms=100), line(3_300, words="w w", until_us=us(at + 3_000)), *[said[what](ms) for what, ms in more],
                row(until + 500, "hearing/line", line=name, final=True, start_us=us(at + 1_000), words="w", sound={"for_ms": until - 1_000}), row(until + 700, "call/verdict", line=name, settled=True, called={"open": True}, at_us=us(at + until + 700)),
                row(until + 1_500, "act/progress", id=f"s{name}", status="started", kind="speech", what="say", cause=name, at_us=us(at + until + 1_500), took_ms=300)]
    told = [*one("a", 0, ("voice", 5_000)), *one("b", 60_000, ("follow", 5_000)), *one("c", 120_000, ("follow", 5_000), ("asked", 6_000)), *one("d", 180_000, ("follow", 5_000), ("asked", 6_000), ("theirs", 7_000)),
            *one("e", 240_000, ("follow", 5_000), ("asked", 13_000), ("theirs", 14_000), sure=0.7), *one("f", 300_000), *one("g", 360_000, ("follow", 4_000), until=5_000)]
    rows = tell(sorted(told, key=lambda row: row[0]))
    # Of f nobody ever knew another voice, and g's went on for two seconds alone.
    assert [step["why"] for step in rows] == list(WHY), [step["why"] for step in rows]
    assert [round(rows[4][what]) for what in ("follow", "asked", "theirs")] == [2_000, 10_000, 11_000] and rows[0]["opens"] and [step["sure"] for step in rows] == [True] * 4 + [False]
    assert verdict(rows).startswith("NO PIECE") and verdict([rows[1]] * 4 + rows) == "A PIECE, if it isn't mended since: not asked"
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
