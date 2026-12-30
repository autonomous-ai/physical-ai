#!/usr/bin/env python3
"""The eyes say "somebody stood up" once the sitter's face has been gone for two seconds. Was it gone?

    never_gone.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    never_gone.py --test

The judge finds the sitter again by place alone: the near face within REACH of its own heights of the last one, or of where they sat (`sitter_in()` in `os/crates/eyes/src/activity.rs`). It isn't told the face's
passing id, which stays the same "for as long as this face stays in view", nor where the head points. So for each `room/stood_up`, by its number: in how many looks of the GONE seconds before it a near face stood that
had been there before those, by its id; how far that face had jumped at most from one look to the next, in its own heights; how far the head turned from one of these looks to the other; and whether that id was there still AFTER
seconds behind the word. **A face of the same id through those two seconds hadn't gone;** were there two before, it may be the other one's. Of any size beside it: whoever leans back is smaller than NEAR, and hasn't gone. Reads `room/stood_up`, `humans/faces/tracked`, `body/joint_states`. Numbers alone, no ids, no clock times: prints are public.
Its last line holds the signs of the head's turns against the record itself, and no page: from one look to the next a face goes mostly the way the turning head sends it. *Up and down, and then left and right, were the wrong way round here on 31 December, by the page.*
"""
import argparse, bisect, datetime, glob, heapq, math, re, sys

import before_it_stood_up
from looked_there import ICT, joints, turn, turned_to

NEAR, REACH = 0.14, 1.0  # the judge's own
GONE, LOST, BACK, AFTER = 2_000, 1_000, 5_000, 5_000  # ms: `STOOD_GONE_US`; the loss itself falls into the second ahead of that; how long before it is looked at; and behind the word


def signs(looks, pointed):
    """Of the moves of a face from a look to the next that a turning head explains by a hundredth of the picture or more: how many went that way, across and up or down."""
    went = {"across": [0, 0], "up or down": [0, 0]}
    for (one, was), (two, now) in zip(looks, looks[1:]):
        if two - one > 500 or not (pointed(one) and pointed(two)):
            continue
        for name in set(was) & set(now):
            # `looks` has them in heights of the picture: back to its shares.
            (x, y, _), (a, b, _) = was[name], now[name]
            there = turned_to(x * 3 / 4, y, pointed(one), pointed(two))
            for way, by_head, moved in (("across", there[0] - x * 3 / 4, (a - x) * 3 / 4), ("up or down", there[1] - y, b - y)) if there else ():
                if abs(by_head) >= 0.01 and moved:
                    went[way][0] += by_head * moved > 0
                    went[way][1] += 1
    return " · ".join(f"{way} {same} of {many}" for way, (same, many) in went.items())


def count(rows, start, end):
    ups, looks, aims, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == "room/stood_up" and at >= start:
            ups.append(at)
        elif topic == "humans/faces/tracked":
            # Each of any size, as wide as its share says and the picture 4 by 3: both ways in its height.
            looks.append((at, {one["id"]: ((one["xmin"] + one["xmax"]) / 2 * 4 / 3, (one["ymin"] + one["ymax"]) / 2, one["ymax"] - one["ymin"]) for one in body.get("faces") or []}))
        elif topic == "body/joint_states":
            turn(aims, at, body)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    points = [aim[0] for aim in aims]
    pointed = lambda at: aims[bisect.bisect_right(points, at) - 1][1:] if aims and points[0] <= at else None
    out = ["| stood up | near faces before it | looks in the two seconds | **with a near face that had been there before** | **the same, of any size** | with another near face alone | it jumped at most, of its heights | the head turned in that jump, degrees | still there 5 s on |", "|---|---:|---:|---:|---:|---:|---:|---:|---|"]
    never = smaller = looked = 0
    for number, at in enumerate(ups, 1):
        before = [look for look in looks if at - GONE - BACK <= look[0] < at - GONE]
        gone = [look for look in looks if at - GONE <= look[0] < at]
        # There before the loss, and not come in just as it happened.
        known = {name for when, faces in before if when < at - GONE - LOST for name, (_, _, tall) in faces.items() if tall >= NEAR}
        # Of the one of them that was there most, and not of two together (Learn on #13270).
        most = lambda least: max((sum(name in faces and faces[name][2] >= least for _, faces in gone) for name in known), default=0)
        same, any_size = most(NEAR), most(0)
        looked += bool(gone and known)
        never += bool(gone) and same >= len(gone) / 2
        smaller += bool(gone) and any_size >= len(gone) / 2
        jump, turned, last = 0.0, None, {}
        for when, faces in before + gone:
            for name, (x, y, tall) in faces.items():
                if tall < NEAR:
                    continue
                if name in last and name in known:
                    was = last[name]
                    far = math.hypot(x - was[1], y - was[2]) / was[3]
                    if far > jump:
                        one, two = pointed(was[0]), pointed(when)
                        jump, turned = far, math.dist(one, two) if one and two else None
                last[name] = (when, x, y, tall)
        later = [faces for when, faces in looks if at + AFTER <= when <= at + 2 * AFTER]
        still = "not looked" if not later else "yes" if any(known & set(faces) for faces in later) else "no"
        near = [{name for name, (_, _, tall) in faces.items() if tall >= NEAR} for _, faces in gone]
        others = sum(bool(names) and not known & names for names in near)
        out.append(f"| no. {number} | {len(known)} | {len(gone)} | **{same}** | **{any_size}** | {others} | {jump:.1f} | {'–' if turned is None else format(turned, '.0f')} | {still} |")
    return "\n".join(out + ["", f"In half of the looks or more of those two seconds the same face was there: **{never} of {looked}**; of any size: **{smaller} of {looked}**. Without looks, or nobody near before: {len(ups) - looked}. The judge's reach is {REACH:.0f} height.", f"The faces went the way the head sent them: {signs(looks, pointed)}"])


def test():
    t0 = 1_798_600_000_000
    look = lambda s, *faces: (t0 + int(s * 1000), "humans/faces/tracked", {"faces": [{"id": name, "xmin": x - 0.06, "xmax": x + 0.06, "ymin": 0.4, "ymax": 0.4 + tall} for name, x, tall in faces]})
    aim = lambda s, yaw: (t0 + int(s * 1000), "body/joint_states", joints(yaw))
    up = lambda s: (t0 + int(s * 1000), "room/stood_up", {"sitting_s": 90})
    tenths = lambda first, last: [n / 10 for n in range(first * 10, last * 10)]
    # The head turns by 30 degrees in one look and the same face stands elsewhere; then somebody goes and nobody is there; then another one alone.
    rows = [aim(0, 0), aim(8, 30)] + [look(s, ("a", 0.5 if s < 8 else 0.2, 0.2)) for s in tenths(0, 20)] + [up(10.05)]
    rows += [look(s, *([("b", 0.5, 0.2)] if s < 38 else [])) for s in tenths(30, 45)] + [up(40.05)]
    rows += [look(s, ("c" if s < 58 else "d", 0.5, 0.2)) for s in tenths(50, 65)] + [up(60.05)]
    # Too small to be the sitter: gone, by the judge's own measure.
    rows += [look(s, ("e", 0.5, 0.2 if s < 78 else 0.1)) for s in tenths(70, 85)] + [up(80.05)]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 90_000)
    lines = told.splitlines()[2:6]
    assert lines[0] == "| no. 1 | 1 | 20 | **20** | **20** | 0 | 2.0 | 30 | yes |", told
    assert lines[1].startswith("| no. 2 | 1 | 20 | **0** | **0** | 0 |") and lines[2].startswith("| no. 3 | 1 | 20 | **0** | **0** | 20 |") and lines[3].startswith("| no. 4 | 1 | 20 | **0** | **20** | 0 |"), told
    assert "**1 of 4**; of any size: **2 of 4**" in told and not re.search(r"\d\d:\d\d", told), told
    # The head turns left and up, and somebody who sits still goes right and down in the picture.
    moved = [(0, 0, 0), (100, 3, 0), (200, 3, 4)]
    still = []
    for at, left, up_by in moved:
        x, y = turned_to(0.5, 0.5, (0, 0), (left, up_by))
        still.append((t0 + at, {"a": (x * 4 / 3, y, 0.2)}))
    assert still[1][1]["a"][0] > still[0][1]["a"][0] and still[2][1]["a"][1] > still[1][1]["a"][1]
    where = {t0 + at: (left, up_by) for at, left, up_by in moved}
    assert signs(still, where.get) == "across 1 of 1 · up or down 1 of 1"
    assert signs(still, lambda at: tuple(-one for one in where[at])) == "across 0 of 1 · up or down 0 of 1"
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
