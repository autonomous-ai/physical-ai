#!/usr/bin/env python3
"""The lamp stood in one spot all day, and 1,011 of its 2,862 looks were at a place "never seen" (the PM, 8260874535 on #13392, 31 December). Would it know its own room, if it went by where it looks? By the record and the joints alone; no model, no picture.

    own_room.py RECORD --from "2026-12-31 08:00" --to "2026-12-31 20:00" --bus FILE...      body/joint_states
    own_room.py --test

A picture is taken as a window of its own width and height, there where the base's turn and the head's tilt aim it. What the arm does beside, by its shoulder and elbow, *carries* the camera elsewhere: near things shift against far ones then, and no turn tells it.
**1. Why was each "never seen"?** In this order:
- *forgotten:* it had looked from just this stand (`Pose::moved`, 5 % at the most) since the time began, and has no picture of it any more. `describe.rs` keeps 32 places, and none after a forget or a shut camera
- *beside:* the nearest known stand lies 5 to 10 %, 10 to 20 % off
- *covered:* the windows it knows, from stands at which the arm carried the camera by less than a tenth, cover nine tenths of this one together
- *new:* none of these
**2. How many would be left, if a place were what's covered?** Gone through from the beginning: a look is asked as new only if the windows of those before cover less than so much of it, and only then it's known. The first hour, in which it looks round, stands by itself; behind it, an hour.

**Bar, the PM's: at most 5 an hour once it has looked round.** The row that has that with the least trusted wins: most of the window covered, least carried. *It says what the joints allow, and not whether the pictures can be laid on each other there: that's the next count, by pictures.* No joints within 0.4 s of a picture: counted apart."""
import argparse, collections, contextlib, datetime, io, statistics, sys, time  # noqa: E401

import whose_new_place as whose

HOUR = 3_600_000
SEEN, GRID = 0.9, 20
RULES = [(share, carried) for carried in (0.05, 0.1, 0.2, 9.0) for share in (0.98, 0.9, 0.75, 0.5)]
WHY = ("forgotten: just this stand", "beside, 5 to 10 %", "beside, 10 to 20 %", "covered by several", "new", "no joints")


def clock(text):
    return datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=datetime.timezone(datetime.timedelta(hours=7))).timestamp() * 1000


def aim(pose):
    return pose["base_yaw"] / whose.WIDE, (pose["head_pitch"] + pose["shoulder"] - pose["elbow"]) / whose.HIGH


def carried(one, other):
    return max(abs(one[name] - other[name]) / whose.HIGH for name in ("shoulder", "elbow"))


def covered(now, known, most):
    """How much of the window `now` the known ones cover together, from stands at which the arm carried the camera by `most`."""
    x, y = aim(now)
    windows = set()         # many lie on each other: to a fiftieth of a picture they're one
    for one in known:
        other = aim(one)
        if abs(other[0] - x) < 1 and abs(other[1] - y) < 1 and carried(one, now) <= most:
            windows.add((round((other[0] - x) * 50) / 50, round((other[1] - y) * 50) / 50))
    points = [(n + 0.5) / GRID - 0.5 for n in range(GRID)]
    return sum(any(abs(across - right) <= 0.5 and abs(along - down) <= 0.5 for right, down in windows) for across in points for along in points) / GRID ** 2


def why(pose, known):
    if pose is None:
        return "no joints"
    nearest = min((whose.moved(one, pose) for one in known), default=9.0)
    if nearest <= 0.05:
        return WHY[0]
    if nearest <= 0.1:
        return WHY[1]
    if nearest <= 0.2:
        return WHY[2]
    return WHY[3] if covered(pose, known, 0.1) >= SEEN else WHY[4]


def left(poses, rule):
    """[when] of the looks that would still be at a place that's new."""
    share, most = rule
    known, out = [], []
    for at, pose in poses:
        if pose is not None and covered(pose, known, most) < share:
            out.append(at)
            known.append(pose)
    return out


def count(looks, times, poses, since, until):
    """`looks`: [(when its picture was taken, whether it had none beside it)]"""
    stands = [(at, never, whose.pose_at(times, poses, at)) for at, never in looks if since <= at < until]
    known, kinds, ago = [], collections.Counter(), []
    for at, never, pose in stands:
        if never:
            kind = why(pose, [one for _, one in known])
            kinds[kind] += 1
            if kind == WHY[0]:
                ago.append((at - max(was for was, one in known if whose.moved(one, pose) <= 0.05)) / 60_000)
        if pose is not None:
            known.append((at, pose))
    rows = {}
    hours = len({(at - since) // HOUR for at, *_ in stands if at - since >= HOUR}) or 1
    for rule in RULES:
        new = left([(at, pose) for at, _, pose in stands], rule)
        first = sum(at - since < HOUR for at in new)
        rows[rule] = first, (len(new) - first) / hours
    return stands, kinds, ago, rows, hours


def tell(looks, times, poses, since, until):
    stands, kinds, ago, rows, hours = count(looks, times, poses, since, until)
    never = sum(kinds.values())
    print(f"{len(stands)} looks, {never} at a place never seen, in {hours} hours behind the first\n\n| why | looks |\n|---|---:|")
    for kind in WHY:
        print(f"| {kind} | {kinds[kind]} |")
    if ago:
        print(f"\nforgotten: it had looked from there {statistics.median(ago):.0f} min before, in the middle")
    print("\n| new only where less than so much is covered | the arm may have carried it by | the first hour | an hour, behind that |\n|---:|---:|---:|---:|")
    for (share, most), (first, later) in rows.items():
        print(f"| {share:.0%} | {'any' if most > 1 else f'{most:.0%}'} | {first} | {'**' if later <= 5 else ''}{later:.1f}{'**' if later <= 5 else ''} |")
    held = [rule for rule in RULES if rows[rule][1] <= 5]
    if never < 50 or sum(at - since >= HOUR for at, *_ in stands) < 50:
        out = "no verdict, too few"
    else:
        out = f"the joints allow it: {held[0][0]:.0%} covered, carried by {'any' if held[0][1] > 1 else f'{held[0][1]:.0%}'}" if held else "MISSED: by the joints it's more than 5 an hour in every row"
    print(f"\n**{out}**")
    return out


def test():
    stand = lambda yaw=0.0, tilt=0.0, lifted=0.0: {"base_yaw": yaw * whose.WIDE, "head_pitch": (tilt - lifted) * whose.HIGH, "shoulder": lifted * whose.HIGH, "elbow": 0.0, "head_roll": 0.0}  # noqa: E731
    assert covered(stand(), [stand()], 0.05) == 1 and covered(stand(), [stand(0.5)], 0.05) == 0.5 and covered(stand(), [], 1) == 0
    assert covered(stand(), [stand(0.5), stand(-0.5)], 0.05) == 1 and covered(stand(), [stand(lifted=0.3)], 0.2) == 0 and covered(stand(), [stand(lifted=0.3)], 9.0) == 1
    known = [stand(), stand(1.0)]
    assert [why(one, known) for one in (stand(0.04), stand(0.08), stand(0.15), stand(0.5), stand(3.0), None)] == list(WHY)
    # One room, looked at for ten hours from stands a little apart, and once an hour somewhere it hasn't been.
    begun, looks, times, poses = 0, [], [], []
    for n in range(600):
        at = n * 60_000
        looks.append((at, True))
        times.append(at)
        poses.append(stand(5 + n // 60) if n % 60 == 30 else stand((n * 7 % 10) / 10))
    with contextlib.redirect_stdout(io.StringIO()) as out:
        got = tell(looks, times, poses, begun, 10 * HOUR)
    assert got == "the joints allow it: 98% covered, carried by 5%", out.getvalue()
    _, _, _, rows, hours = count(looks, times, poses, begun, 10 * HOUR)
    assert hours == 9 and rows[0.98, 0.05][1] <= 1.5 and rows[0.5, 0.05][0] <= rows[0.98, 0.05][0], rows
    # A whole day is done in a minute.
    began = time.monotonic()
    many = [(n * 12_000, stand((n * 37 % 400) / 100, (n * 11 % 200) / 100, (n * 3 % 30) / 100)) for n in range(3_000)]
    count([(at, n % 3 == 0) for n, (at, _) in enumerate(many)], [at for at, _ in many], [pose for _, pose in many], 0, 10 * HOUR)
    assert time.monotonic() - began < 60, time.monotonic() - began
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    ask.add_argument("--bus", nargs="+", required=True)
    args = ask.parse_args()
    looks, _, steps = whose.looks_and_thoughts(args.record)
    _, times, poses = whose.read(args.bus, steps)
    if not times:
        sys.exit("NO RESULT: no reading of all five joints")
    tell(looks, times, poses, clock(args.since), clock(args.until))


if __name__ == "__main__":
    main()
