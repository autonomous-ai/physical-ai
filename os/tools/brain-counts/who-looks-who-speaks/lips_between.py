#!/usr/bin/env python3
"""Two of the places where `lost_where.py` finds the speaker of a line lost in the eyes (Mirror PM's 8192268805, 29 Dec): *read, and between yes and no*, and *known late, no lips of theirs read by then*. Why?
From the bus's record; no model is asked, nothing is written down. Counts and seconds only: no word, name, number, picture or time of day.

    python3 -B lips_between.py --from 08:02 [--to 14:53] [--day YYYY-MM-DD] FILE...       files and topics as for `lost_where.py`, and voice/state
    python3 -B lips_between.py --test

**What it looks for.** The eyes read a face's lips a second at a time, and those seconds follow each other from when the *face* came near (`asd.rs`, `due_us`), not from when the *line* began. The world takes each second of which more
than half lies in the line, and each counts alike (`speaker.rs`, `by`). So a line's first and last second may be half silence, or somebody else's words; and its first may end late.
A second is *whole* if 9 tenths of it lie in the line, else it is *at the edge*.

**Between yes and no,** the face that fits best:
- *its whole seconds alone tell that they said it*, or *that they didn't*: the edges made it unclear
- *only seconds at the edge*: there was no whole one
- *between by its whole seconds too*: the model itself
**Late,** by the first second of theirs that was told. *Usual* is what it takes from a second's end until it is told, in the middle, over all of them:
- *it took longer than usual*, and else it was in time
- *a second before it wasn't read*, and would have been in time
- *they came near in the middle of it*: from then on no whole second could have come in time
- *laid to the line's begin, a second would have been in time*
- *settled before any whole second could be told*

**Bars, set before the run (30 Dec), over both columns together: lines to the lamp, and others with a near face there.** Under 20 of a kind: the numbers alone.
- the edges: half or more by "its whole seconds alone" or "only at the edge", **and** in 2 of 3 lines that have both, whatever became of them, the edge fits worse than the whole ones (20 lines or more). Without the second it is chance: fewer
  seconds swing more
- the model: half or more "between by its whole seconds too". Then nothing here can mend it, and it needs people of whom it is written down who spoke
- late: whichever of the five holds half or more
- **and no mend by the whole seconds alone if it would tell another face** in any line in which the world names one
Nothing is built by this count alone. Whether the one whose lips fit really spoke, nobody wrote down.
"""
import argparse
import bisect
import collections
import datetime
import statistics

import lost_where as lw

day_of = lw.day_of
S, WHOLE, LEAST = day_of.S, 0.9, 20
YES, NO, EDGE, MODEL = BETWEEN = ("its whole seconds alone tell that they said it", "its whole seconds alone tell that they didn't", "only seconds at the edge", "between by its whole seconds too")
SLOW, LEFT, CAME, LAID, SOONER = LATE = ("it took longer than usual", "a second before it wasn't read", "they came near in the middle of it", "laid to the line's begin, a second would have been in time", "settled before any whole second could be told")


def inside(read_us, start_us, end_us):
    return (min(end_us, read_us) - max(start_us, read_us - S)) / S


def reads_of(day, start_us, end_us):
    """{who: [(second's end, fit, share of it in the line, told at)]}, of those that the world takes."""
    found = collections.defaultdict(list)
    for (who, read_us), (fit, at) in day.near_reads(start_us, end_us):
        if lw.tells(read_us, start_us, end_us):
            found[who].append((read_us, fit, inside(read_us, start_us, end_us), at))
    return found


def names(reads, people):
    """Who said it by these reads alone, as the world judges; None where it wouldn't tell."""
    fits = sorted(((statistics.fmean(one[1] for one in reads[who]), who) for who in people if reads.get(who)), reverse=True)
    if len(fits) < len(people) or not fits:
        return None
    return fits[0][1] if fits[0][0] >= lw.SAID_IT and all(fits[0][0] - other >= lw.AHEAD for other, _ in fits[1:]) else None


def whole_of(reads):
    """The whole seconds alone; of whoever has none, those they have."""
    return {who: [one for one in all_ if one[2] >= WHOLE] or all_ for who, all_ in reads.items()}


def why_between(reads, people):
    best = max((who for who in people if reads.get(who)), key=lambda who: statistics.fmean(one[1] for one in reads[who]))
    own = [one for one in reads[best] if one[2] >= WHOLE]
    if not own:
        return EDGE
    fit = statistics.fmean(one[1] for one in own)
    return YES if fit >= lw.SAID_IT else NO if fit < lw.DID_NOT else MODEL


def why_late(day, who, start_us, end_us, settled_us, usual_us):
    ends = {read_us: at for read_us, _, _, at in reads_of(day, start_us, end_us)[who]}
    first = min(ends, key=lambda read_us: ends[read_us])
    if first + usual_us <= settled_us:
        return SLOW
    if first - S > start_us + S // 2 and first - S + usual_us <= settled_us and near_since(day, who, first - S) <= first - 2 * S:
        return LEFT
    if start_us + S + usual_us > settled_us:
        return SOONER
    return CAME if near_since(day, who, first) + S + usual_us > settled_us else LAID


def near_since(day, who, until_us):
    """Since when `who` has been near without a gap of a second, at `until_us`."""
    since = until_us
    if not hasattr(day, "times"):
        day.times = [at for at, _ in day.looks]
    for at, faces in reversed(day.looks[:bisect.bisect_right(day.times, (until_us + day.offset) / 1000)]):
        at_us = at * 1000 - day.offset
        if since - at_us > S or until_us - at_us > 30 * S:
            break
        if any(one[0] == who for one in faces):
            since = at_us
    return since


def read(rows):
    rows, _ = day_of.one_clock([row for row in rows if row[1] is not None])
    day = day_of.Day(rows)
    if day.offset is None:
        raise SystemExit("no clock in common")
    lines, settled, known = lw.gather(rows)
    looks = [(at, body.get("faces") or []) for at, topic, body in rows if topic == day_of.FACES]
    times, ends = [at for at, _ in looks], [end for _, end in day.sounded]
    took = [at * 1000 - day.offset - end_us for (_, end_us), (_, at) in day.reads.items()]
    usual_us = statistics.median(took) if took else 0
    did, pairs, by_whole, beside = collections.Counter(), [], collections.Counter(), collections.defaultdict(list)
    for name, line in lines.items():
        start_us, end_us = line[0], line[0] + line[1] * 1000
        begin, end = ((us + day.offset) / 1000 for us in (start_us, end_us))
        own = looks[bisect.bisect_left(times, begin):bisect.bisect_right(times, end)] or looks[bisect.bisect_left(times, begin - lw.BEFORE_MS):bisect.bisect_right(times, begin)]
        near = max((sum(face["ymax"] - face["ymin"] >= day_of.NEAR for face in faces) for _, faces in own), default=0)
        at, to_it = settled.get(name, (None, False))
        if not any(faces for _, faces in own) or not (to_it or near):
            continue
        told, reads = day.said.get(name), reads_of(day, start_us, end_us)
        where = lw.place(day, line, own, told, at, known.get(name))
        for all_ in reads.values():
            whole, edge = [one[1] for one in all_ if one[2] >= WHOLE], [one[1] for one in all_ if one[2] < WHOLE]
            if whole and edge:
                pairs.append(statistics.fmean(whole) - statistics.fmean(edge))
        there = collections.Counter(who for look, faces in own for who in {day.who(face["id"], look) for face in faces})
        people = [who for who, n in there.items() if n * 2 >= len(own)]
        if told and told[0][0] == "face" and people:
            now = names(whole_of(reads), people)
            by_whole["the same" if now == told[0][1] else "nobody" if now is None else "**another**"] += 1
        if where == lw.DOUBT:
            did[why_between(reads, people), to_it] += 1
            did["another in view had no read", to_it] += any(not reads.get(who) for who in people)
        elif where == lw.LATE_EYES:
            did[why_late(day, told[0][1], start_us, end_us, at * 1000 - day.offset, usual_us) if reads.get(told[0][1]) else "no second of theirs is in the record", to_it] += 1
        if where in (lw.DOUBT, lw.KNOWN):
            sounded = bisect.bisect_left(ends, begin)
            beside[where].append((line[2] is not None and line[2] < lw.SOFT_DB, sounded < len(ends) and day.sounded[sounded][0] <= end, near > 1, line[1] < 2000))
    return did, pairs, by_whole, beside, usual_us, len(took)


def verdicts(did, pairs, by_whole):
    n = {kind: did[kind, True] + did[kind, False] for kind in (*BETWEEN, *LATE)}
    all_, worse = sum(n[kind] for kind in BETWEEN), sum(one > 0 for one in pairs)
    out = []
    if all_ < LEAST:
        out.append("between: too few to say")
    elif n[MODEL] * 2 >= all_:
        out.append("between: **the model itself**")
    elif len(pairs) < LEAST:
        out.append("between: the edges, but too few lines have both to say that it isn't chance")
    else:
        out.append("between: **the edges**" if worse * 3 >= len(pairs) * 2 else "between: by the edges, and no more than chance gives")
    if by_whole["**another**"]:
        out.append("**the whole seconds alone would tell another face: no mend that way**")
    late = sum(n[kind] for kind in LATE)
    top = max(LATE, key=lambda kind: n[kind])
    out.append("late: too few to say" if late < LEAST else f"late: **{top}**" if n[top] * 2 >= late else "late: no kind holds half")
    return out


def show(did, pairs, by_whole, beside, usual_us, reads):
    for title, kinds in (("read, and between yes and no", (*BETWEEN, "another in view had no read")), ("known late, no lips of theirs read by then", (*LATE, "no second of theirs is in the record"))):
        print(f"| {title} | to the lamp | others with a near face there |\n|---|---:|---:|")
        for kind in kinds:
            print(f"| {'*beside it: ' + kind + '*' if kind.startswith('another in') else kind} | {did[kind, True]} | {did[kind, False]} |")
        print()
    print(f"- from a second's end until it is told: {usual_us / S:.1f} s in the middle, over {reads}")
    if pairs:
        print(f"- faces in a line with whole seconds and some at the edge: {len(pairs)}; the edge fits worse in {sum(one > 0 for one in pairs)}, by {statistics.median(pairs):.2f} in the middle")
    print("- lines in which the world names a face, by the whole seconds alone: " + ", ".join(f"{what} {n}" for what, n in by_whole.most_common()))
    for where, name in ((lw.DOUBT, "between"), (lw.KNOWN, "known in time")):
        those = beside[where]
        print(f"- {name}, {len(those)}: " + ", ".join(f"{what} {sum(one[at] for one in those)}" for at, what in enumerate(("soft, under 12 dB", "the lamp sounded in it", "two near faces or more", "under 2 s"))))
    for one in verdicts(did, pairs, by_whole):
        print("- " + one)


def test():
    host, zero = 5_000_000, 1_010_000

    def day(*lines):
        """Each line: what it is, then its seconds [(who, end in ms after the line's begin, fit, told in ms)], ms long, settled at, told at, who was told, from when to when who isn't there."""
        rows, said = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})], {}
        for n, (seconds, ms, settled, told, who, since) in enumerate(lines):
            at, name = zero + n * 40_000, f"l-{n}"
            for off in range(-3000, 6000, 100):
                faces = []
                for one in sorted({one[0] for one in seconds}):
                    if since.get(one, (0, 0))[0] <= off < since.get(one, (0, 0))[1]:
                        continue
                    newest = max((sec for sec in seconds if sec[0] == one and sec[3] <= off), key=lambda sec: sec[1], default=None)
                    faces.append({"id": f"{one}{n}", "ymin": 0.1, "ymax": 0.4, "yaw": 0.1, **({"speaking": {"lips": {"fit": newest[2], "end_us": (at + newest[1]) * 1000 - host}}} if newest else {})})
                rows.append((at + off, day_of.FACES, {"faces": faces}))
            rows.append((at + ms, day_of.LINE, {"line": name, "final": True, "words": "x", "start_us": at * 1000 - host, "sound": {"for_ms": ms, "over_room_db": 20}}))
            rows.append((at + settled, day_of.VERDICT, {"line": name, "at_us": (at + settled) * 1000 - host, "settled": True, "called": {"open": True}}))
            said = {**said, name: ("face", f"{who}{n}") if who else (None, None)}
            rows.append((at + told, day_of.WORLD, {"people": [], "said": dict(said)}))
        return read(sorted(rows, key=lambda row: row[0]))

    def told(*lines):
        did, *rest = day(*lines)
        return {kind: n for (kind, _), n in did.items() if n and kind in (*BETWEEN, *LATE)}, did, rest

    def sec(who, end, fit, after=500):
        return who, end, fit, end + after
    unsure = lambda *seconds: (seconds, 2600, 2700, 2700, None, {})  # noqa: E731
    assert told(unsure(sec("a", 600, -4), sec("a", 1600, 1.0), sec("a", 2600, 0.5)))[0] == {YES: 1}
    assert told(unsure(sec("a", 600, 2.0), sec("a", 1600, -3.0), sec("a", 2600, -2.0)))[0] == {NO: 1}
    assert told(unsure(sec("a", 1600, -1.2), sec("a", 2600, -1.3)))[0] == {MODEL: 1}
    assert told(((sec("a", 700, -1.2),), 900, 1000, 1000, None, {}))[0] == {EDGE: 1}
    # The other one in view was read too, and it is the best that is looked at.
    assert told(unsure(sec("a", 1600, -1.2), sec("b", 1600, -4.0)))[0] == {MODEL: 1}
    # Late. A line of 2 s, known at 4 s; the usual time is 0.5 s, by the seconds of a line that was in time.
    usual = ([sec("a", end, 1.0) for end in (1000, 2000, 3000, 4000, 5000)], 2000, 3000, 3000, "a", {})
    late = lambda *seconds, settled=2600, ms=2000, since=None: (seconds, ms, settled, 4500, "a", since or {})  # noqa: E731
    for want, line in ((SLOW, late(("a", 1700, 1.0, 3200))), (LEFT, late(sec("a", 2300, 1.0))), (LAID, late(sec("a", 1400, 1.0), settled=1600, ms=1500)), (SOONER, late(sec("a", 1400, 1.0), settled=1400, ms=1300)),
                       (CAME, late(sec("a", 2200, 1.0), since={"a": (-3000, 1200)})), (CAME, late(sec("a", 2200, 1.0), since={"a": (-1500, 1200)}))):
        got = told(usual, line)[0]
        assert got == {want: 1}, (want, got)
    # A line the world names, by its whole seconds alone: the same one, nobody, another.
    named = lambda *seconds: (seconds, 2600, 3300, 3300, "a", {})  # noqa: E731
    for want, line in (("the same", named(sec("a", 1600, 1.0))), ("nobody", named(sec("a", 600, 3.0), sec("a", 1600, -1.5))), ("**another**", named(sec("a", 600, 5.0), sec("a", 1600, -2.0), sec("b", 600, -4.0), sec("b", 1600, 0.0))),
                       ("nobody", named(sec("a", 1600, 1.0), sec("b", 1600, 0.9))), ("nobody", named(sec("a", 1600, 1.0), sec("b", 4600, 1.0)))):
        assert dict(told(line)[2][1]) == {want: 1}, (want, told(line)[2][1])
    # The edge against the whole.
    _, _, (pairs, *_) = told(unsure(sec("a", 600, -4), sec("a", 1600, 1.0), sec("a", 2600, 0.0)))
    assert pairs == [4.5], pairs
    # The bars.
    made = lambda pairs, other=0, **n: verdicts(collections.Counter({(globals()[kind], True): k for kind, k in n.items()}), pairs, collections.Counter({"**another**": other}))  # noqa: E731
    good, half = [1.0] * 14 + [-1.0] * 7, [1.0, -1.0] * 10
    assert made(good, YES=8, EDGE=3, MODEL=10)[0] == "between: **the edges**" and made(half, YES=8, EDGE=3, MODEL=10)[0].endswith("chance gives")
    assert made(good, YES=10, MODEL=10)[0] == "between: **the model itself**" and made(good, YES=19)[0].endswith("too few to say")
    assert "isn't chance" in made(good[:19], YES=20)[0] and "another face" in made(good, other=1, YES=20)[1]
    assert made(good, LAID=10, SLOW=10)[-1] == f"late: **{SLOW}**" and made(good, LAID=9, SLOW=8, LEFT=4)[-1].endswith("holds half") and made(good, LAID=19)[-1].endswith("too few to say")
    show(*day(usual, late(sec("a", 1400, 1.0), settled=1600, ms=1500), unsure(sec("a", 600, -4), sec("a", 1600, 1.0))))
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    show(*read(sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])))


if __name__ == "__main__":
    main()
