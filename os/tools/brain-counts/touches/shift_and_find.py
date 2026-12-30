#!/usr/bin/env python3
"""In an empty room the small look finds things that moved. How far had the lamp's own head gone between its two pictures, by the joints?

    python3 -B -I shift_and_find.py --day FOLDER BUS... --from HH:MM[:SS] --to HH:MM[:SS] [--not HH:MM:SS-HH:MM:SS ...]
    python3 -B -I shift_and_find.py --test

FOLDER with the thinking's own `day.*.jsonl`, BUS with `body/joint_states`, both as for `night_watch.py`. No model is asked, nothing is started or written; no word of
what it saw is printed, only our own for the kind (new, gone, moved, changed; came, left).

- **A look** with an older picture beside it: the record has when each of the two was taken, `body/joint_states` where the five joints stood then (the two readings around it, drawn
  between; none within 0.4 s of it: left out and counted).
- **How far** as the lamp itself has it (`Pose::moved`, `picture_moved`): how much of the picture's width or height a still thing is moved by, the larger of the two, and each joint of the arm and head by
  itself as well. *Two pictures are one place for it up to 0.05.* Beside it the shift that a flat picture would really have, across and down.
- The PM, 31 Dec, 2:32, on real pictures of the office laid on each other: 1 of 15 found at a shift of 0, 4 at 2 of 100, 12 at 5.

**What it can't say:** a breath also carries the head up and down and rolls it, which no shift undoes; the joints' numbers have that in them, a cut of the pictures wouldn't mend it. The pictures
of one bin may also lie farther apart in time, so that stands beside it. **And it goes by an empty room:** with somebody there a find may be right.

**Bars, set before any run (31 Dec 2026, 2:45):** the shift is the cause if of the looks with 0.02 and more at least 6 of 10 found something, and of those under 0.01 at most 2 of 10. Under eight looks on
either side: no verdict. In between, "partly".

**Second question, bars set before 2:50 with the first print read (65 of 96 found something) and this one not:** laying the two on each other and cutting them takes the flat shift away and leaves what the arm's
rise and the head's roll do. So of the looks whose flat shift, the larger of across and down, was under 0.01: did they find something where the arm and head had yet gone by 0.02 and more? 5 of 10 and more:
**a second cause, and no cut mends it**; 2 of 10 and fewer: the cut is enough. Under eight such looks: no verdict."""
import argparse, bisect, math, os, statistics, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import night_watch  # noqa: E402
import nobody  # noqa: E402

NAMES = ("base_yaw", "head_pitch", "shoulder", "elbow", "head_roll")
# `CAMERA_TURN`: half the camera's picture in a servo's counts, across and down.
WIDE, HIGH = (2 * counts * 2 * math.pi / 4096 for counts in (760, 555))
EDGES, FAR_S, FEW = (0.0025, 0.005, 0.01, 0.02, 0.03, 0.05), 0.4, 8


def pose_at(times, poses, at):
    n = bisect.bisect_left(times, at)
    if n == 0 or n == len(times) or times[n] - at > FAR_S or at - times[n - 1] > FAR_S:
        return None
    share = (at - times[n - 1]) / ((times[n] - times[n - 1]) or 1)
    return {name: poses[n - 1][name] + share * (poses[n][name] - poses[n - 1][name]) for name in NAMES}


def moved(was, now):
    """(`Pose::moved`, across, down)."""
    aim = lambda pose: pose["head_pitch"] + pose["shoulder"] - pose["elbow"]  # noqa: E731
    across, down = (was["base_yaw"] - now["base_yaw"]) / WIDE, (aim(was) - aim(now)) / HIGH
    alone = [abs(was[name] - now[name]) / HIGH for name in NAMES[1:]]
    return max(abs(across), abs(down), *alone), across, down


def pairs(looks, times, poses):
    out, lost = [], 0
    for one in looks:
        if not (one["beside"] and one["said"] and one["since"] and one.get("newer")):
            continue
        was, now = pose_at(times, poses, one["since"]), pose_at(times, poses, one["newer"])
        if was is None or now is None:
            lost += 1
            continue
        out.append((*moved(was, now), one["newer"] - one["since"], one["said"][:2], math.degrees(abs(was["head_roll"] - now["head_roll"]))))
    return out, lost


def show(found, lost):
    print(f"{len(found)} looks with an older picture, both placed by the joints; {lost} more couldn't be placed")
    if not found:
        return "NO RESULT"
    print("\n| the head had gone, of the picture | looks | found something | of these a thing · somebody | the older picture was, s |\n|---|---:|---:|---:|---:|")
    edges = [0.0, *EDGES, math.inf]
    for low, high in zip(edges, edges[1:]):
        those = [one for one in found if low <= one[0] < high]
        if those:
            finds = [one for one in those if any(one[4])]
            print(f"| {low * 100:g} {f'to {high * 100:g}' if high < math.inf else 'and more'} % | {len(those)} | {len(finds)} | {sum(bool(one[4][0]) for one in finds)} · {sum(bool(one[4][1]) for one in finds)} | {statistics.median(one[3] for one in those):.0f} |")
    for name, those in (("found something", [one for one in found if any(one[4])]), ("found nothing", [one for one in found if not any(one[4])])):
        if those:
            middle = lambda n: statistics.median(abs(one[n]) for one in those) * 100  # noqa: E731,B023
            print(f"\n{name}, {len(those)}: gone by {middle(0):.2f} % in the middle, across {middle(1):.2f}, down {middle(2):.2f}", end="")
    far, near = ([one for one in found if one[0] >= 0.02], [one for one in found if one[0] < 0.01])
    a, b = sum(any(one[4]) for one in far), sum(any(one[4]) for one in near)
    held = "no verdict, too few" if min(len(far), len(near)) < FEW else "THE SHIFT IS THE CAUSE" if a * 10 >= len(far) * 6 and b * 10 <= len(near) * 2 else "NOT THE SHIFT ALONE" if b * 10 > len(near) * 4 else "partly"
    flat = lambda one: max(abs(one[1]), abs(one[2]))  # noqa: E731
    print("\n\n| the flat shift, which a cut takes away | arm and head had gone under 2 %: looks, found | 2 to 3 % | 3 % and more | rolled by, degrees, found · not |\n|---|---:|---:|---:|---:|")
    for low, high, name in ((0, 0.005, "under 0.5 %"), (0.005, 0.01, "0.5 to 1 %"), (0.01, 0.02, "1 to 2 %"), (0.02, math.inf, "2 % and more")):
        those = [one for one in found if low <= flat(one) < high]
        cell = lambda a, z: "{1} of {0}".format(len(x := [one for one in those if a <= one[0] < z]), sum(any(one[4]) for one in x))  # noqa: E731,B023
        rolled = lambda yes: "–" if not (x := [one[5] for one in those if any(one[4]) == yes]) else f"{statistics.median(x):.1f}"  # noqa: E731,B023
        print(f"| {name} | {cell(0, 0.02)} | {cell(0.02, 0.03)} | {cell(0.03, math.inf)} | {rolled(True)} · {rolled(False)} |")
    left = [one for one in found if flat(one) < 0.01 and one[0] >= 0.02]
    c = sum(any(one[4]) for one in left)
    second = "no verdict, too few" if len(left) < FEW else "A SECOND CAUSE, no cut mends it" if c * 2 >= len(left) else "the cut is enough" if c * 10 <= len(left) * 2 else "partly"
    print(f"\n**flat under 1 %, and yet gone by 2 % and more: {c} of {len(left)} found something. {second}**")
    print(f"\n**2 % and more: {a} of {len(far)} found something; under 1 %: {b} of {len(near)}. {held}**")
    return held


def test():
    # As the lamp has it: 1 degree of the base is 1/133.6 of the width, of the pitch 1/97.6 of the height.
    zero = dict.fromkeys(NAMES, 0.0)
    assert abs(moved(zero, {**zero, "base_yaw": math.radians(13.36)})[0] - 0.1) < 1e-3 and abs(moved(zero, {**zero, "head_pitch": math.radians(9.756)})[0] - 0.1) < 1e-3
    both = moved(zero, {**zero, "shoulder": 0.1, "elbow": 0.1})  # The arm carries the head and doesn't turn it: no shift, and still moved.
    assert abs(both[2]) < 1e-9 and both[0] > 0.05
    times, poses = [float(n) / 10 for n in range(10_000)], [{**zero, "head_pitch": 0.03 * math.sin(n / 10 * 0.7)} for n in range(10_000)]
    assert pose_at(times, poses, 5.05) and pose_at(times, poses, 2_000.0) is None and pose_at(times[:50] + times[80:], poses[:50] + poses[80:], 6.5) is None
    looks = []
    for n in range(80):
        one = {"at": 10.0 + n * 11, "beside": True, "since": 10.0 + n * 11 - 7.3, "newer": 10.0 + n * 11 - 0.2}
        far = moved(pose_at(times, poses, one["since"]), pose_at(times, poses, one["newer"]))[0]
        looks.append({**one, "said": ("moved", "", False) if far >= 0.02 else ("", "", None)})
    looks += [{**looks[0], "beside": False}, {**looks[0], "said": None}, {**looks[0], "newer": 5_000.0}]
    found, lost = pairs(looks, times, poses)
    assert (len(found), lost) == (80, 1) and show(found, lost) == "THE SHIFT IS THE CAUSE"
    assert show([(*one[:4], ("moved", ""), 0.0) for one in found], 0) == "NOT THE SHIFT ALONE" and show(found[:5], 0) == "no verdict, too few"
    # The arm rises without turning the head: no flat shift, and the finds are there all the same.
    rises = [{**zero, "shoulder": 0.05 * math.sin(n / 10 * 0.7), "elbow": 0.05 * math.sin(n / 10 * 0.7)} for n in range(10_000)]
    placed, _ = pairs([{**one, "said": ("moved", "", False)} for one in looks[:80]], times, rises)
    assert all(max(abs(one[1]), abs(one[2])) < 1e-9 for one in placed) and sum(one[0] >= 0.02 for one in placed) >= FEW
    show(placed, 0)
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--day")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--not", dest="without", action="append", default=[], help="a stretch to leave out")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        return test()
    if not (said.day and said.first and said.last and said.files):
        args.error("--day, --from, --to and BUS, please")
    a, z = nobody.seconds(said.first), nobody.seconds(said.last)
    out = [tuple(map(nobody.seconds, one.split("-"))) for one in said.without]
    of_day = lambda at: (at + 7 * 3600) % 86400  # noqa: E731
    _, looks = night_watch.thoughts(said.day, lambda at: a <= of_day(at) < z and not any(x <= of_day(at) < y for x, y in out))
    read = sorted(((at, body) for name in nobody.each_file(said.files) for at, topic, body in nobody.messages(name) if topic == night_watch.JOINTS), key=lambda row: row[0])
    kept = [(at, dict(zip(body["name"], body["position"]))) for at, body in read]
    kept = [(at, pose) for at, pose in kept if all(name in pose for name in NAMES)]
    if not kept:
        return "NO RESULT: no body/joint_states with all five joints"
    found, lost = pairs(looks, [at for at, _ in kept], [pose for _, pose in kept])
    if show(found, lost) == "NO RESULT":
        return "NO RESULT: no look with an older picture between these times"


if __name__ == "__main__":
    sys.exit(main())
