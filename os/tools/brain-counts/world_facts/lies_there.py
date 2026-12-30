#!/usr/bin/env python3
"""Somebody lies on the floor who stood there a moment ago. Could the eyes' bodies say so?

    lies_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    lies_there.py --test

`humans/bodies/tracked` has 17 points of one person at most, a few times a second, and only while somebody may be at the lamp. Lying is told from standing by the way from the hips to the shoulders, so it wants a shoulder and a hip
the eyes are sure of (SURE, their own bar for a shoulder). This counts, of all looks with a body, in how many these are there, and how that way lay: up, aslant, or level.
**On a day on which nobody fell each stretch of "level" is a false cry.** A stretch: LONG ms and more of it, with no look that says up. Whether somebody lay there no script can say.
Reads `humans/bodies/tracked`. Numbers alone, no clock times: prints are public.
"""
import argparse, datetime, glob, heapq, math, re, sys

import what_arrived
from looked_there import ICT

SURE = 0.3  # `Body::SHOULDER_SURE`
ASLANT, LEVEL = 30, 60  # degrees from upright
LONG, HOLE = 2_000, 1_500  # ms: a stretch; and longer than this without a look ends one


def way(body):
    """How many degrees from upright the way from the hips to the shoulders is, 180 for head down; None where one of them isn't sure."""
    sure = lambda *which: [body["keypoints"][at] for at in which if body["keypoints"][at]["score"] >= SURE]
    shoulders, hips = sure(5, 6), sure(11, 12)
    if not (shoulders and hips):
        return None
    mean = lambda points, axis: sum(point[axis] for point in points) / len(points)
    # Shares of a picture 4 by 3.
    across, up = (mean(shoulders, "x") - mean(hips, "x")) * 4 / 3, mean(hips, "y") - mean(shoulders, "y")
    return math.degrees(math.atan2(abs(across), up))


def count(rows, start, end):
    looks = [(at, body["bodies"]) for at, topic, body in rows if topic == "humans/bodies/tracked" and start <= at <= end]
    if not looks:
        sys.exit("NOTHING READ: no humans/bodies/tracked in that stretch")
    looks.sort(key=lambda look: look[0])
    found = [(at, max(bodies, key=lambda one: one["score"])) for at, bodies in looks if bodies]
    shoulder = sum(any(body["keypoints"][at]["score"] >= SURE for at in (5, 6)) for _, body in found)
    ways = [(at, way(body)) for at, body in found]
    known = [one for one in ways if one[1] is not None]
    part = lambda many, of: f"{many} ({100 * many / of:.0f} of 100)" if of else "0"
    stretches, run = [], []
    for at, how in known + [(math.inf, 0)]:
        if how >= LEVEL and (not run or at - run[-1] <= HOLE):
            run.append(at)
            continue
        if run and run[-1] - run[0] >= LONG:
            stretches.append((run[-1] - run[0]) / 1000)
        run = [at] if how >= LEVEL else []
    up, aslant, level = (sum(low <= how < high for _, how in known) for low, high in ((0, ASLANT), (ASLANT, LEVEL), (LEVEL, 181)))
    return "\n".join([
        "| | |", "|---|---:|",
        f"| looks at bodies | {len(looks)} |", f"| with one | {part(len(found), len(looks))} |", f"| a shoulder is sure | {part(shoulder, len(found))} |",
        f"| **a shoulder and a hip, so how they are is known** | **{part(len(known), len(found))}** |",
        f"| of those upright · aslant · **level** | {up} · {aslant} · **{level}** |",
        f"| **stretches of level, {LONG // 1000} s and more** | **{len(stretches)}**, the longest {max(stretches, default=0):.0f} s |"])


def test():
    t0 = 1_798_600_000_000

    def look(s, shoulders=None, hips=None):
        points = [{"x": 0.5, "y": 0.5, "score": 0.1} for _ in range(17)]
        for which, at in (((5, 6), shoulders), ((11, 12), hips)):
            for n in which if at else ():
                points[n] = {"x": at[0], "y": at[1], "score": 0.8}
        return t0 + int(s * 1000), "humans/bodies/tracked", {"stamp": t0 / 1000 + s, "bodies": [{"score": 0.6, "keypoints": points}] if shoulders else []}

    up, flat = ((0.5, 0.3), (0.5, 0.7)), ((0.3, 0.8), (0.6, 0.82))
    rows = [look(n / 4, *up) for n in range(40)] + [look(10 + n / 4, *flat) for n in range(20)] + [look(15 + n / 4, *up) for n in range(4)]
    # One look of it is no stretch, nor is somebody at a desk who shows no hip.
    rows += [look(16, *flat), look(16.25, *up)] + [look(20 + n / 4, up[0]) for n in range(40)] + [look(40 + n) for n in range(5)]
    told = count(rows, t0, t0 + 60_000)
    assert "| looks at bodies | 111 |" in told and "| with one | 106 (95 of 100) |" in told and "**66 (62 of 100)**" in told, told
    assert "| 45 · 0 · **21** |" in told and "| **1**, the longest 5 s |" in told and not re.search(r"\d\d:\d\d", told), told
    assert round(way(look(0, *up)[2]["bodies"][0])) == 0 and way(look(0, *flat)[2]["bodies"][0]) > 80 and way(look(0, up[1], up[0])[2]["bodies"][0]) == 180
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
    print(count(heapq.merge(*map(what_arrived.lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
