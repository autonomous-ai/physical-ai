#!/usr/bin/env python3
"""When the lamp turns its head, by how much does what it sees move in the picture: everywhere alike, or more at the edge than in the middle?

    lens.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    lens.py --test

Two pictures are laid on each other by one shift (`both.rs`), or by where each point looked (`laid.rs`), and both take a lens for granted. One in which a picture's share is as wide as an angle moves everything alike; a pinhole as wide as
this camera moves what is at the edge several times as far. `crates/sim/src/warp.rs` says that "a lens this wide is not a pinhole", and by how much nobody has measured.
So: each time the head turned by TURN degrees or more to the side between two rests, and the same face, by its passing id, stood whole in the picture just before and just after: how far its middle moved for each degree, by where it stood.
People move as well, so it goes by the middle one of many. By `age_ms` a look is of when it was taken; one without isn't counted.
**Read it so:** the measured column near "alike": one shift is right. Near "a pinhole": it is right at one place in the picture and wrong elsewhere, by the difference of the two rows.
Reads `humans/faces/tracked`, `body/joint_states`. Numbers alone, no clock times: prints are public.
"""
import argparse, bisect, datetime, glob, heapq, math, re, sys

import before_it_stood_up
from looked_there import ICT, VIEW, joints, middle, turn, turned_to
from head_or_face_first import turns

TURN, REST, WITHIN = 3.0, 300, 1_500  # degrees; ms behind a turn until the arm has stopped trembling; ms before and behind it in which a look is taken
ALIKE = 133.6  # degrees from side to side, by `CAMERA_TURN` (760 counts from the middle to the edge)
BINS = (0.0, 0.1, 0.2, 0.3, 0.5)


def pinhole(off):
    """Shares of the picture for a degree, at `off` from its middle."""
    long = 0.5 / math.tan(math.radians(VIEW / 2))
    return long * (1 + (off / long) ** 2) * math.radians(1)


def count(rows, start, end):
    looks, aims, n = [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == "humans/faces/tracked" and body.get("age_ms") is not None:
            whole = [one for one in body.get("faces") or [] if one["xmin"] > 0.01 and one["xmax"] < 0.99]
            looks.append((at - body["age_ms"], {one["id"]: (one["xmin"] + one["xmax"]) / 2 for one in whole}))
        elif topic == "body/joint_states":
            turn(aims, at, body)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    looks.sort(key=lambda look: look[0])
    times, points = [look[0] for look in looks], [aim[0] for aim in aims]
    pointed = lambda at: aims[bisect.bisect_right(points, at) - 1][1:] if points and points[0] <= at else None
    every = turns(aims)
    moving = lambda at: any(one[0] - 50 <= at <= one[1] + REST for one in every)
    found = []
    for began, rest, _ in every:
        before = [k for k in range(bisect.bisect_left(times, began - WITHIN), bisect.bisect_left(times, began)) if not moving(times[k])]
        behind = [k for k in range(bisect.bisect_right(times, rest + REST), bisect.bisect_right(times, rest + REST + WITHIN)) if not moving(times[k])]
        if not (before and behind):
            continue
        (one, was), (two, now) = looks[before[-1]], looks[behind[0]]
        left = pointed(two)[0] - pointed(one)[0]
        # Mostly to the side: a turn up or down carries what stands at the side along a curve.
        if abs(left) < TURN or abs(pointed(two)[1] - pointed(one)[1]) > abs(left) / 2:
            continue
        found += [((was[name] + now[name]) / 2, (now[name] - was[name]) / left, abs(left)) for name in set(was) & set(now)]
    out = ["| from the middle of the picture | faces | **shares of the picture for a degree, in 1,000: the middle one** | half of them lie within | if alike everywhere | if a pinhole |", "|---|---:|---:|---|---:|---:|"]
    for low, high in zip(BINS, BINS[1:]):
        its = sorted(moved * 1_000 for place, moved, _ in found if low <= abs(place - 0.5) < high)
        mean = middle([abs(place - 0.5) for place, _, _ in found if low <= abs(place - 0.5) < high])
        if its:
            out.append(f"| {low:.1f} to {high:.1f} | {len(its)} | **{middle(its):.1f}** | {its[len(its) // 4]:.1f} to {its[3 * len(its) // 4]:.1f} | {1_000 / ALIKE:.1f} | {pinhole(mean) * 1_000:.1f} |")
    turned = middle([by for _, _, by in found])
    return "\n".join(out + ["", f"{len(found)} faces over {len(every)} turns; the head had turned by {turned:.0f} degrees in the middle" if found else "", "*Under 20 faces in a row it says little.*"])


def test():
    t0 = 1_798_600_000_000

    def played(lens):
        rows, at, left = [], 0, 0.0
        for n in range(60):
            place, by = -55 + 110 * (n % 12) / 11, 6 if n % 2 else -6
            for step in range(40):
                # At rest for a second and a half, a second of turning, and at rest again.
                now = left + by * min(max((step - 15) / 10, 0), 1)
                x = lens(place, now - left)
                rows.append((t0 + at, "body/joint_states", joints(now)))
                rows.append((t0 + at + 80, "humans/faces/tracked", {"age_ms": 80, "faces": [{"id": f"f{n}", "xmin": x - 0.02, "xmax": x + 0.02, "ymin": 0.4, "ymax": 0.6}]}))
                at += 100
            left += by
        return count(sorted(rows, key=lambda row: row[0]), t0, t0 + at + 1_000)

    # `place`: how many degrees to the right of where the head points at first. Turned to the left it lies further to the right.
    alike = played(lambda place, by: 0.5 + (place + by) / ALIKE)
    hole = played(lambda place, by: 0.5 + math.tan(math.radians(place + by)) / math.tan(math.radians(VIEW / 2)) / 2)
    row = lambda told: [[float(cell.strip("* ")) for cell in (line.split(" | ")[2], line.split(" | ")[4], line.split(" | ")[5].strip(" |"))] for line in told.splitlines()[2:] if " to " in line[:12]]
    assert len(row(alike)) >= 3 and all(abs(is_so - as_alike) < 0.3 for is_so, as_alike, _ in row(alike)), alike
    assert len(row(hole)) >= 3 and all(abs(is_so - as_hole) < 0.1 * as_hole for is_so, _, as_hole in row(hole)), hole
    assert row(hole)[-1][0] > 2 * row(hole)[0][0] and not re.search(r"\d\d:\d\d", hole), hole
    # The same pinhole as `turned_to` reckons with.
    assert abs((turned_to(0.9, 0.5, (0, 0), (0.1, 0))[0] - 0.9) / 0.1 - pinhole(0.4)) < 0.0005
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
