#!/usr/bin/env python3
"""The head's roll is to come home quickly as the lamp begins to think, 101 to 169 counts in well under a second (Peter-actor on #13392, 8271692061). Do the ears take such a move for somebody who speaks? A line that begins
just then holds the answer back until it is known that nobody spoke. By the record alone: no sound, no model, no word.

    python3 -B -I the_roll_and_the_ear.py RUN...      folders with bus.jsonl(.gz), or such files: body/joint_states, hearing/turn, speaker/played
    python3 -B -I the_roll_and_the_ear.py --test

A move: `head_roll` turns by 60 counts and more within a second; moves that touch are one. Left out: with a line open as it begins, or with the lamp's loudspeaker sounding in it or in the second before.
Of each: did a line begin in it, or up to 0.3 s behind it? Apart: where the other joints stood still (under 10 counts each), and by how fast the roll went at its quickest, counts in a second.
Beside them how often a line begins in as long a time with all joints at rest, as somebody may really have spoken.
Bar, set on 1 January before any run, for moves of 100 to 180 with the other joints still: a line in at most 1 of 20 more of them than at rest. Under 20 such moves: NOT COUNTED."""
import bisect, gzip, json, math, os, sys

COUNTS, ROLL = 4_096 / math.tau, "head_roll"
SPEEDS = ((60, 100), (100, 180), (180, 10_000))


def read(path):
    if os.path.isdir(path):
        path = next(one for one in (os.path.join(path, name) for name in ("bus.jsonl", "bus.jsonl.gz")) if os.path.exists(one))
    joints, begins, over, played = [], {}, {}, []
    with (gzip.open(path, "rt", errors="replace") if path.endswith(".gz") else open(path, errors="replace")) as file:
        for text in file:
            if not any(topic in text[:200] for topic in ('"body/joint_states"', '"hearing/turn"', '"speaker/played"')):
                continue
            try:
                row = json.loads(text)
            except ValueError:
                continue
            topic, at, body = row["t"], row["at"], row["b"]
            if topic == "body/joint_states":
                where = dict(zip(body.get("name") or [], body.get("position") or []))
                if ROLL in where:
                    joints.append((at, {name: value * COUNTS for name, value in where.items()}))
            elif topic == "hearing/turn":
                begins.setdefault(body["line"], at)
                if body.get("state") == "ended":
                    over[body["line"]] = at
            elif (body.get("level") or 0) > 0.02 and body["end_us"] > body["start_us"]:
                played.append(at)
    return sorted(joints, key=lambda one: one[0]), sorted((at, over.get(line, at)) for line, at in begins.items()), sorted(played)


def within(times, since, until):
    return bisect.bisect_right(times, until) > bisect.bisect_left(times, since)


def moves_of(joints):
    """(from, to, the roll's most within a second, the most any other joint went in it)."""
    out, first = [], 0
    for n, (at, where) in enumerate(joints):
        while joints[first][0] < at - 1_000:
            first += 1
        far = max((abs(where[ROLL] - joints[k][1][ROLL]) for k in range(first, n)), default=0)
        if far < 60:
            continue
        # From when it last stood where it came from.
        since = next(joints[k][0] for k in range(n, first - 1, -1) if abs(where[ROLL] - joints[k][1][ROLL]) >= far - 3)
        if out and since <= out[-1][1] + 100:
            out[-1][1], out[-1][2] = at, max(out[-1][2], far)
        else:
            out.append([since, at, far])
    ats = [at for at, _ in joints]
    for move in out:
        its = [where for _, where in joints[bisect.bisect_left(ats, move[0]):bisect.bisect_right(ats, move[1])]]
        move.append(max((max(one[name] for one in its) - min(one[name] for one in its) for name in its[0] if name != ROLL), default=0))
    return out


def count(path):
    joints, lines, played = read(path)
    begins = [at for at, _ in lines]
    free = lambda since, until: not within(played, since - 1_000, until + 300) and not any(at < since <= over for at, over in lines)
    moved = [(far, others < 10, within(begins, since, until + 300)) for since, until, far, others in moves_of(joints) if free(since, until)]
    # At rest: every whole 1.3 s in which no joint went 10 counts.
    rest, k = [], 0
    while k < len(joints):
        since, j = joints[k][0], k
        while j < len(joints) and joints[j][0] < since + 1_300:
            j += 1
        its = [where for _, where in joints[k:j]]
        if j < len(joints) and len(its) > 3 and all(max(one[name] for one in its) - min(one[name] for one in its) < 10 for name in its[0]) and free(since, since + 1_000):
            rest.append(within(begins, since, since + 1_300))
        k = max(j, k + 1)
    return moved, rest


def report(moved, rest, out=print):
    share = lambda some: f"{sum(some)} of {len(some)}" + (f", {100 * sum(some) / len(some):.0f} of 100" if some else "")
    out("| the roll, counts in a second | a line began, other joints still | with other joints |\n|---|---:|---:|")
    for low, high in SPEEDS:
        its = [[line for far, still, line in moved if low <= far < high and still == alone] for alone in (True, False)]
        out(f"| {low} to {high} | {share(its[0])} | {share(its[1])} |" if high < 10_000 else f"| {low} and more | {share(its[0])} | {share(its[1])} |")
    out(f"| at rest, as long a time | {share(rest)} | |")
    its = [line for far, still, line in moved if 100 <= far < 180 and still]
    if len(its) < 20 or not rest:
        return out(f"\n{len(its)} moves of 100 to 180 with the other joints still: NOT COUNTED")
    more = sum(its) / len(its) - sum(rest) / len(rest)
    out(f"\n**{'HELD' if more <= 0.05 else 'MISSED'}:** {100 * more:.0f} of 100 more than at rest, 5 allowed")


def test():
    import tempfile
    rows, rolled = [], 0
    for ms in range(0, 60_000, 50):
        # Quick moves of 120 counts in 0.5 s at 10, 20, 30 and 40 s; at 30 another joint goes along.
        rolled += 12 if ms % 10_000 < 500 and 10_000 <= ms < 50_000 else 0
        rows.append({"t": "body/joint_states", "at": ms, "b": {"name": ["base_yaw", ROLL], "position": [(50 if ms >= 30_200 else 0) / COUNTS, rolled / COUNTS]}})
    turn = lambda line, at, state: {"t": "hearing/turn", "at": at, "b": {"line": line, "state": state}}
    rows += [turn("a", 20_300, "speaking"), turn("a", 21_500, "ended"), turn("b", 39_000, "speaking"), turn("b", 45_000, "ended"), turn("c", 55_100, "speaking"), turn("c", 55_900, "ended")]
    with tempfile.TemporaryDirectory() as run:
        with open(os.path.join(run, "bus.jsonl"), "w") as file:
            file.write("\n".join(map(json.dumps, rows)) + "\n")
        moved, rest = count(run)
    assert [(round(far), still, line) for far, still, line in moved] == [(120, True, False), (120, True, True), (120, False, False)], moved
    assert sum(rest) == 2 and len(rest) > 20, rest
    for its, wanted in (([(120, True, False)] * 19 + [(120, True, True)], "**HELD"), ([(120, True, True)] * 3 + [(120, True, False)] * 20, "**MISSED"), ([(120, True, False)] * 19, "19 moves")):
        told = []
        report(its, [False] * 50, told.append)
        assert told[-1].strip().startswith(wanted), told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        parts = [count(path) for path in sys.argv[1:]]
        report([one for moved, _ in parts for one in moved], [one for _, rest in parts for one in rest])
    else:
        sys.exit(__doc__)
