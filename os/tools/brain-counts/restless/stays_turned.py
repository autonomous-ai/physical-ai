#!/usr/bin/env python3
"""Row 3: somebody has gone, or the look at them is over. Does the lamp turn back, or does its base stay turned to an empty chair (Echo, 8222840137 on #13196: a small glance of its own holds the base on its way home)?

    python3 -B -I stays_turned.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...     the bus's record, as for `there_and_back.py`
    python3 -B -I stays_turned.py --test

Topics: body/joint_states body/gaze_command, and what `restless.py` reads to tell who asked for a move.

- **Home** isn't on the bus. It is where the base stands most while it has nothing to follow, within 10 degrees of its servo's middle: the homes known so far are 2 and 5 degrees from there. *Where it stands most of all can't be asked: a base
  that mostly stays turned would call that home.* Is it there for less than a twentieth of that time there's no home to be told, and no verdict.
- **An end** is a face it followed, then nothing for 15 s or more: `gaze.rs` lets go after at most 6 s and goes back at 60 counts a second, 8 s for the farthest. It counts if the base stood more than 8 degrees from home as the face went.
- **It stays turned** if the base is still more than 8 degrees from home after these 15 s. How long: until it's nearer, or has something to follow again, or somebody asks for a move of 5 cm or more.
- Left out: an end within whose 15 s somebody else asked for a move of 5 cm or more, as the base may stand where it was sent; and one where the joints aren't in the record as the 15 s are over.

**Bars, before any run,** over ten ends: it stays turned in a fifth of them or more: that's a fault people see. In one of twenty or less: it isn't. *It can't say* that a glance of its own is the cause, nor whether anybody was looking. Counts alone: no word, no name."""
import argparse, bisect, collections, datetime, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import how_big, restless, there_and_back  # noqa: E402
from there_and_back import FACE, NONE, OWN  # noqa: E402

YAW, DEGREE = how_big.idle.JOINTS.index("base_yaw"), 4096 / 360
WAIT_S, FAR, STEP, MIDDLE, HOLE_S = 15.0, 8.0, 2.0, 10.0, 1.0
GLANCE_S, LONG_S = 14.0, 10.0


def home(parts, turned):
    """(the degrees it stands at most with nothing to follow, the share of that time)"""
    times, stood = [at for at, _ in turned], collections.Counter()
    for since, until, what, _ in parts:
        if what == NONE:
            stood.update(round(degrees / STEP) for _, degrees in turned[bisect.bisect_left(times, since):bisect.bisect_right(times, until)])
    middle = [one for one in stood if abs(one * STEP) <= MIDDLE]
    if not middle:
        return None, 0
    # Where a home lies on the line between two steps it is one home.
    most = max(middle, key=lambda one: stood[one - 1] + stood[one] + stood[one + 1])
    near = {one: stood[one] for one in (most - 1, most, most + 1)}
    return STEP * sum(one * n for one, n in near.items()) / sum(near.values()), sum(near.values()) / sum(stood.values())


def ends(parts, moves, turned, at_home):
    """[(how long it stayed turned beyond the 15 s, 0 where it had turned back; how long it had followed that face)], and how many were left out."""
    times, out, left = [at for at, _ in turned], [], 0
    others = sorted(at for at, by, _, size, *_ in moves if by not in OWN and size >= how_big.SEEN_CM)
    off = lambda at: abs(turned[min(bisect.bisect_left(times, at), len(turned) - 1)][1] - at_home)
    # A face let go is said as nothing at once, and again and again: two such parts are one.
    for before, now in zip(parts, parts[1:]):
        if before[2] != FACE or now[2] != NONE or now[1] - now[0] < WAIT_S or off(now[0]) <= FAR:
            continue
        due = now[0] + WAIT_S
        if any(now[0] - 1 <= at <= due for at in others):
            left += 1
            continue
        until = min([at for at in others if at > due] + [now[1]])
        stays = turned[bisect.bisect_left(times, due):bisect.bisect_right(times, until)]
        if not stays or stays[0][0] - due > HOLE_S:
            # Where it stood then isn't in the record: that's no turning back (Echo).
            left += 1
            continue
        back = next((at for at, degrees in stays if abs(degrees - at_home) <= FAR), until)
        out.append((max(0.0, back - due) if abs(stays[0][1] - at_home) > FAR else 0.0, before[1] - before[0]))
    return out, left


def show(parts, moves, seconds, turned):
    at_home, share = home(parts, turned)
    if at_home is None:
        return print("never within reach of the servo's middle with nothing to follow: no home to be told")
    stayed, left = ends(parts, moves, turned, at_home)
    long = [s for s, _ in stayed if s]
    print(f"joints for {seconds / 60:.1f} min · home is {at_home:.0f} degrees from the servo's middle, {100 * share:.0f} of 100 of the time it had nothing to follow\n\n"
          f"a face it was turned to by more than {FAR:.0f} degrees was over, and nothing came for {WAIT_S:.0f} s: {len(stayed)} · left out, as somebody asked for a move or no joint is told: {left}\n"
          f"still turned after that: {len(long)}" + (f", for {statistics.median(long):.0f} s more in the middle, {max(long):.0f} at most, {sum(long) / 60:.1f} min together" if long else ""))
    # The cause that was named for it (8222840137): a glance of its own that began while it was still turned. None begins in the first seconds of a look, so it could only be behind a longer one, and the base would be held for as long as the glance.
    print(f"\n| it had followed that face for | ends | still turned after {WAIT_S:.0f} s | {LONG_S:.0f} s more and longer |\n|---|---:|---:|---:|")
    for name, its in ((f"under {GLANCE_S:.0f} s", [s for s, f in stayed if f < GLANCE_S]), (f"{GLANCE_S:.0f} s and longer", [s for s, f in stayed if f >= GLANCE_S])):
        print(f"| {name} | {len(its)} | {sum(s > 0 for s in its)} | {sum(s >= LONG_S for s in its)} |")
    if long:
        print("each: " + " · ".join(f"{s:.0f} s more, behind {f:.0f} s" for s, f in stayed if s))
    said = "no home to be told" if share < 1 / 20 else "too few to say" if len(stayed) < 10 else "yes, a fault people see" if len(long) * 5 >= len(stayed) else "no" if len(long) * 20 <= len(stayed) else "now and then, no verdict"
    print(f"\n**It stays turned to an empty chair: {len(long)} of {len(stayed)}: {said}**")
    return said


def test():
    def lamp(goes_back, asks=()):
        """Twenty faces, a minute apart: it turns 25 degrees, and either comes back 8 s after they're gone or stays 40 s."""
        gaze = [(100 * n, how_big.GAZE, {"thing": None, "face": {"x": 0} if 50 <= n / 10 % 60 < 55 else None}) for n in range(12_000)]
        yaw = lambda s: 3 + 25 * (52 <= s % 60 or s >= 60 and s % 60 < (3 if goes_back(int(s // 60)) else 35))
        return there_and_back.followed(gaze), [(s, by, "x", 9, 9, 9, 1.0) for s, by in asks], 1_200, [(n / 5, yaw(n / 5)) for n in range(6_000)]
    assert show(*lamp(lambda n: True)) == "no"
    parts, moves, _, turned = lamp(lambda n: False)
    at_home, share = home(parts, turned)
    assert abs(at_home - 3) < 1.1 and share > 1 / 20, (at_home, share)
    stayed, left = ends(parts, moves, turned, at_home)
    assert len(stayed) >= 18 and not left and all(24 < s < 26 and 4 < f < 6 for s, f in stayed), stayed
    assert show(*lamp(lambda n: False)) == "yes, a fault people see" and show(*lamp(lambda n: n % 2)) == "yes, a fault people see"
    assert show(*lamp(lambda n: n % 10 != 5)) == "now and then, no verdict"
    # Somebody else's move within the 15 s leaves it out; later it ends the count of that one.
    parts, moves, _, turned = lamp(lambda n: False, [(60, "thought"), (135, "thought")])
    stayed, left = ends(parts, moves, turned, at_home)
    assert left == 1 and stayed[0][0] < 7, (stayed, left)
    # A hole in the joints just as the 15 s are over says nothing.
    parts, moves, _, turned = lamp(lambda n: False)
    stayed, left = ends(parts, moves, [one for one in turned if not (one[0] >= 60 and 5 < one[0] % 60 < 49)], at_home)
    assert not stayed and left >= 18, (stayed, left)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS = tuple({*restless.TOPICS, how_big.JOINTS, how_big.GAZE})
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    begin, end = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    end += 86_400_000 * (end < begin)     # past midnight
    found = sorted((row for file in files for row in restless.rows(file) if begin - 60_000 <= row[0] < end and (row[0] >= begin or row[1] not in (how_big.JOINTS, how_big.GAZE))), key=lambda row: row[0])
    found = list(restless.by_start(found))
    if not any(row[1] == how_big.GAZE for row in found):
        sys.exit(f"not one {how_big.GAZE} in this record")
    moves, seconds, _ = how_big.measure(found)
    show(there_and_back.followed(found), moves, seconds, [(at, counts[YAW] / DEGREE) for at, counts in how_big.joints(found)])


if __name__ == "__main__":
    main()
