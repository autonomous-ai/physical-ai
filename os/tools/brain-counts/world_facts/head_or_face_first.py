#!/usr/bin/env python3
"""The eyes say "somebody stood up", and the lamp's own head had turned in those seconds. Which came first, the head's turn or the loss of the face?

    head_or_face_first.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    head_or_face_first.py --test

For each `room/stood_up`, by its number, and from the last look that had a near face GONE ms and more before it: when the turn of the head that lies nearest began and when it was at rest, in seconds, *minus is before that look*; by how
many degrees; and whether the place where that face had been was in the picture as the word came. A turn is what goes on with no rest of REST ms, by TURN degrees or more, as `BodyPosture::AIM_STEP` has a change of the aim.
And beside them every other time that a near face was lost for GONE ms and no word came: in how many the head was turning at that look, and in how many it began before it. *Without that nobody knows whether a turning head has to do with the word at all (tests-9674 on #13270).*
**The head first: it took the face out, and nobody can say that they went. The face first: the head went after them.** Reads `room/stood_up`, `humans/faces/tracked`, `body/joint_states`. Numbers alone, no clock times: prints are public.
"""
import argparse, bisect, datetime, glob, heapq, math, re, sys

import before_it_stood_up
from looked_there import ICT, joints, turn, turned_to

NEAR, GONE = 0.14, 2_000  # the judge's own
REST, TURN, NEARBY = 300, 3.0, 3_000  # ms, degrees, ms: a turn further off than this has nothing to do with it


def turns(aims):
    """[(began, at rest, degrees)] of each turn. `aims` has a word at each half degree, and one a second at rest."""
    out, run = [], []
    for one, two in zip(aims, aims[1:]):
        if math.dist(one[1:], two[1:]) < 0.5:
            continue
        if run and one[0] - run[-1][0] > REST:
            out.append(run)
            run = []
        # At rest the last word may be a second old: the turn began just before the first new one.
        run += [two] if run else [(max(one[0], two[0] - REST), *one[1:]), two]
    whole = [(run[0][0], run[-1][0], max(math.dist(run[0][1:], point[1:]) for point in run)) for run in out + ([run] if run else [])]
    return [one for one in whole if one[2] >= TURN]


def count(rows, start, end):
    ups, looks, aims, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == "room/stood_up" and at >= start:
            ups.append(at)
        elif topic == "humans/faces/tracked":
            near = [one for one in body.get("faces") or [] if one["ymax"] - one["ymin"] >= NEAR]
            if near:
                one = max(near, key=lambda face: face["ymax"] - face["ymin"])
                looks.append((at, (one["xmin"] + one["xmax"]) / 2, (one["ymin"] + one["ymax"]) / 2))
        elif topic == "body/joint_states":
            turn(aims, at, body)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    every, points = turns(aims), [aim[0] for aim in aims]
    pointed = lambda at: aims[bisect.bisect_right(points, at) - 1][1:] if points and points[0] <= at else None
    out = ["| stood up | the last near look, s before it | the head began to turn, s from that look | at rest, s from that look | by, degrees | **first** | their place as it was said |", "|---|---:|---:|---:|---:|---|---|"]
    times = [look[0] for look in looks]
    of_a_word, turning = set(), 0
    sums = {"the head": 0, "the face": 0, "no turn": 0}
    for number, at in enumerate(ups, 1):
        k = bisect.bisect_right(times, at - GONE) - 1
        if k < 0:
            out.append(f"| no. {number} | none | – | – | – | – | – |")
            continue
        lost, x, y = looks[k]
        of_a_word.add(k)
        turning += any(one[0] <= lost <= one[1] for one in every)
        off = lambda one: 0 if one[0] <= lost <= one[1] else min(abs(one[0] - lost), abs(one[1] - lost))
        near = min((one for one in every if off(one) <= NEARBY and one[0] <= at), key=lambda one: (off(one), -one[2]), default=None)
        first = "no turn" if near is None else "the head" if near[0] <= lost else "the face"
        sums[first] += 1
        was, now = pointed(lost), pointed(at)
        there = turned_to(x, y, was, now) if was and now else None
        place = "not known" if not (was and now) else "in the picture" if there and all(0 <= one <= 1 for one in there) else "out of it"
        told = f"{(near[0] - lost) / 1000:.1f} | {(near[1] - lost) / 1000:.1f} | {near[2]:.0f}" if near else "– | – | –"
        out.append(f"| no. {number} | {(at - lost) / 1000:.1f} | {told} | **{first}** | {place} |")
    others = [at for k, at in enumerate(times) if at >= start and k not in of_a_word and (times[k + 1] if k + 1 < len(times) else end) - at >= GONE]
    then = sum(any(one[0] <= at <= one[1] for one in every) for at in others)
    behind = sum(any(at < one[0] <= at + GONE for one in every) for at in others)
    beside = f"Turning at the last near look: **{turning} of {len(of_a_word)}** of these, and **{then} of {len(others)}** other losses without the word; at {behind} of those it began within two seconds behind it."
    seconds = sum(max(0, min(one[1], end) - max(one[0], start)) for one in every)
    all_the_while = f"Of the whole stretch the head turned in {100 * seconds / (end - start):.0f} of 100 seconds."
    return "\n".join(out + ["", beside, all_the_while, " · ".join(f"{name} first: {many}" if name != "no turn" else f"{name}: {many}" for name, many in sums.items())])


def test():
    t0 = 1_798_600_000_000
    tenths = lambda first, last: [n / 10 for n in range(int(first * 10), int(last * 10))]
    look = lambda s, x=0.1: (t0 + int(s * 1000), "humans/faces/tracked", {"faces": [{"id": "a", "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.4, "ymax": 0.6}]})
    up = lambda s: (t0 + int(s * 1000), "room/stood_up", {"sitting_s": 90})
    # To the right by 30 degrees within a second, from 9.5 s on, the face lost at 10; then the face lost at 40, and the head goes after it to the left at 41; then a head that rests.
    left = lambda s: 0 if s < 9.5 else max(-30, -30 * (s - 9.5)) if s < 25 else 0 if s < 41 else min(20, 20 * (s - 41)) if s < 55 else 0
    rows = [(t0 + int(s * 1000) + 1, "body/joint_states", joints(left(s))) for s in tenths(0, 90)]
    rows += [look(s) for s in tenths(0, 10) + tenths(30, 40) + tenths(60, 70) + tenths(73, 80)] + [up(12.2), up(42.2), up(82.2)]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 90_000)
    lines = [line.split(" | ") for line in told.splitlines()[2:5]]
    assert lines[0][5] == "**the head**" and lines[0][6].startswith("out of it") and lines[0][4] == "30" and -0.8 < float(lines[0][2]) < -0.3 < float(lines[0][3]), told
    assert lines[1][5] == "**the face**" and lines[1][6].startswith("in the picture") and 0.8 <= float(lines[1][2]) < 1.3, told
    assert lines[2][5] == "**no turn**" and lines[2][6].startswith("in the picture"), told
    # One more loss, at 70, with the head at rest and no word.
    assert "Turning at the last near look: **1 of 3** of these, and **0 of 1** other losses" in told and "the head turned in 3 of 100 seconds" in told, told
    assert "the head first: 1 · the face first: 1 · no turn: 1" in told and not re.search(r"\d\d:\d\d", told), told
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    print(count(heapq.merge(*map(before_it_stood_up.lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
