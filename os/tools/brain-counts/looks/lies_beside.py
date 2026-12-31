#!/usr/bin/env python3
"""The head has turned by 5 to 15 of 100 of the picture: can the lamp lay the two views on each other, see that nothing is another, and still see a cup that is? (L, piece (B): 164 of 294 places "never seen" lay so far beside one it knew, 8260894983 on #13392.)
By the small grey pictures of a recorded hour, on the Mac they lie on. No model; it prints counts alone, no picture and no time.

    uv run --no-project --with numpy python lies_beside.py GREYS WIDE HIGH POSES
    uv run --no-project --with numpy python lies_beside.py --test

GREYS: the pictures one after the other, a byte a point, of any size from 160 by 120 on. POSES: a line for each, JSON: {"at_ms": …, "base_yaw": …, "head_pitch": …, "shoulder": …, "elbow": …, "head_roll": …}, in radians as `body/joint_states` has them; null where the body didn't say.

**A pair** is two still pictures, each the same as the one a second before it, at most a minute apart, with the head moved between them; the newest of each still stretch. In a minute hardly anything is put down, so nearly all of these should show the same.
**Laid** as the program would: from where the joints say, then a point at a time to where they fit best, up to 24 points of 160. Held against each other cell by cell (`another.rs`: the mean of 10 by 10 points, 8 of 255 apart by every shift of one point), only where both show it.
**A cup:** a patch of 12 by 12 points, 45 lighter or darker, laid into the newer view at four places both show. Is its cell another then?

| | bar, set on 1 January, 00:50, before any run |
|---|---|
| by the joints 5 to 10 of 100 beside | in 80 of 100 pairs no cell is another |
| 10 to 15 | in 60 of 100 |
| the cup, in those pairs | found in 98 of 100 |
Fewer than thirty pairs in a row: no verdict of it. *Held: such a view needs no question. Missed: it's asked as today, and the small encoder has to do it.*
*It can't show* a change that was real in that minute, which counts against it, nor what our Qwen makes of such a pair (`laid.py --far`)."""
import argparse, collections, json, math, pathlib, sys, tempfile  # noqa: E401

import numpy as np

WIDE, HIGH, CELL, STEP, REACH = 160, 120, 10, 8, 24
TURN = [2 * counts * 2 * math.pi / 4096 for counts in (760, 555)]       # `CAMERA_TURN`, from edge to edge
BANDS = ((0.0, 0.05), (0.05, 0.10), (0.10, 0.15), (0.15, 0.25))
BARS = {(0.05, 0.10): 80, (0.10, 0.15): 60}
STILL_MS, PAIR_MS, FEW = 1_000, 60_000, 30


def small(grey, wide, high):
    """The mean of what falls into each point, as `Grey::shrunk`."""
    across, down = np.arange(wide) * WIDE // wide, np.arange(high) * HIGH // high
    sums = np.zeros((HIGH, WIDE), np.int64)
    np.add.at(sums, (down[:, None], across[None, :]), grey.reshape(high, wide))
    return sums // np.outer(np.bincount(down, minlength=HIGH), np.bincount(across, minlength=WIDE)).clip(1)


def shared(one, other, right, down):
    """What both show, the other lying so far to the right and down."""
    top, left, end, side = max(0, -down), max(0, -right), min(HIGH, HIGH - down), min(WIDE, WIDE - right)
    return one[top:end, left:side], other[top + down:end + down, left + right:side + right], (top, left)


def laid(one, other, start):
    """The shift at which they fit best, a point at a time from `start`."""
    apart = lambda by: np.abs(np.subtract(*shared(one, other, *by)[:2])).mean()  # noqa: E731
    best = (apart(start), start)
    while True:
        right, down = best[1]
        near = min((apart(by), by) for by in ((right + 1, down), (right - 1, down), (right, down + 1), (right, down - 1)) if max(map(abs, by)) <= REACH)
        if near[0] >= best[0]:
            return best[1]
        best = near


def others(one, other, by):
    """The cells of `one` that show something else, of those both show whole but for a point."""
    out, sums = set(), []
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            right, down = by[0] + x, by[1] + y
            top, left, end, side = (max(0, -down), max(0, -right), min(HIGH, HIGH - down), min(WIDE, WIDE - right))
            difference = np.full((HIGH, WIDE), np.nan)
            difference[top:end, left:side] = one[top:end, left:side] - other[top + down:end + down, left + right:side + right]
            sums.append(difference)
    seen = ~np.isnan(np.stack(sums)).any(0)
    for row in range(HIGH // CELL):
        for column in range(WIDE // CELL):
            at = np.s_[row * CELL:(row + 1) * CELL, column * CELL:(column + 1) * CELL]
            if seen[at].sum() < CELL * CELL // 2:
                continue
            means = [one_[at][seen[at]].mean() for one_ in sums]
            if min(means) >= STEP or max(means) <= -STEP:
                out.add((row, column))
    return out


def aim(pose):
    return pose["base_yaw"], pose["head_pitch"] + pose["shoulder"] - pose["elbow"]


def moved(was, now):
    """`Pose::moved`"""
    a, b = aim(was), aim(now)
    return max(abs(a[0] - b[0]) / TURN[0], abs(a[1] - b[1]) / TURN[1], *(abs(was[name] - now[name]) / TURN[1] for name in ("shoulder", "elbow", "head_roll", "head_pitch")))


def start_of(was, now):
    """Where the older lies beside the newer by the aim, in points."""
    a, b = aim(was), aim(now)
    clamp = lambda at: max(-REACH, min(REACH, int(round(at))))  # noqa: E731
    return clamp((b[0] - a[0]) / TURN[0] * WIDE), clamp((b[1] - a[1]) / TURN[1] * HIGH)


def stretches(views):
    """[(at, pose, picture)], the newest of each still stretch: the same as a second before, and the head as well."""
    out, before = [], None
    for at, pose, grey in views:
        if before is None or at - before[0] >= STILL_MS:
            still = before is not None and pose and before[1] and moved(before[1], pose) < 0.01 and not others(grey, before[2], (0, 0))
            if still:
                if out and out[-1][3]:
                    out[-1] = (at, pose, grey, True)
                else:
                    out.append((at, pose, grey, True))
            elif out:
                out[-1] = (*out[-1][:3], False)
            before = (at, pose, grey)
    return [one[:3] for one in out]


def count(views):
    """{band: [(cells another, how many of the four cups were found)]}"""
    out, still = collections.defaultdict(list), stretches(views)
    for (was_at, was_pose, was), (at, pose, now) in zip(still, still[1:]):
        by = moved(was_pose, pose)
        band = next((one for one in BANDS if one[0] <= by < one[1]), None)
        if at - was_at > PAIR_MS or band is None or by < 0.005:
            continue
        lay = laid(now, was, start_of(was_pose, pose))
        found = 0
        for n, (row, column) in enumerate(((4, 5), (4, 10), (7, 6), (7, 9))):
            cup = now.copy()
            at_ = np.s_[row * CELL - 1:row * CELL + 11, column * CELL - 1:column * CELL + 11]
            cup[at_] = np.clip(cup[at_] + (45 if (cup[at_].mean() < 128) else -45), 0, 255)
            found += (row, column) in others(cup, was, laid(cup, was, start_of(was_pose, pose)))
        out[band].append((len(others(now, was, lay)), found))
    return out


def tell(found):
    print("| the head moved by, of 100 | pairs | no cell another | one or two | more | the cup found |\n|---|---:|---:|---:|---:|---:|")
    out = {}
    for band in BANDS:
        rows = found.get(band, [])
        n = len(rows)
        same, few = sum(cells == 0 for cells, _ in rows), sum(cells in (1, 2) for cells, _ in rows)
        cups = [cup for cells, cup in rows if cells == 0]
        print(f"| {band[0] * 100:.0f} to {band[1] * 100:.0f} | {n} | {same} | {few} | {n - same - few} | {sum(cups)} of {len(cups) * 4} |")
        if band in BARS:
            held = same * 100 >= BARS[band] * n and sum(cups) * 100 >= 98 * len(cups) * 4
            out[band] = "no verdict, too few" if n < FEW else "held" if held else "MISSED"
    print("\n**" + " · ".join(f"{low * 100:.0f} to {high * 100:.0f}: {said}" for (low, high), said in out.items()) + "**")
    return out


def test():
    rng = np.random.default_rng(1)
    room = np.kron(rng.integers(30, 220, (40, 60)), np.ones((8, 8), int))           # a wall of things, 320 by 480
    pose = lambda right: {"base_yaw": right / WIDE * TURN[0], "head_pitch": 0.0, "shoulder": 0.0, "elbow": 0.0, "head_roll": 0.0}  # noqa: E731
    view = lambda right: (room[100:100 + HIGH, 150 + right:150 + right + WIDE] + rng.integers(-3, 4, (HIGH, WIDE))).clip(0, 255)  # noqa: E731
    def hour(bend):
        out, at = [], 0
        for n in range(80):
            right = (n % 2) * (12 if n % 4 < 2 else 20)
            for _ in range(9):
                shown = view(right)
                if bend and n % 2:          # near things have shifted against far ones
                    shown = np.concatenate([shown[:60], np.roll(shown[60:], 9, 1)])
                out.append((at, pose(right), shown))
                at += 333
        return out
    assert laid(view(0), view(14), (0, 0)) != (0, 0) and laid(view(14), view(0), (12, 0)) == (14, 0), laid(view(14), view(0), (12, 0))
    good = count(hour(False))
    print("a room that only shifts:")
    assert tell(good) == {(0.05, 0.10): "held", (0.10, 0.15): "held"}, {band: rows[:4] for band, rows in good.items()}
    print("near things shift against far ones:")
    assert set(tell(count(hour(True))).values()) == {"MISSED"}
    with tempfile.TemporaryDirectory() as folder:
        greys, poses = pathlib.Path(folder, "g"), pathlib.Path(folder, "p")
        some = hour(False)[:60]
        greys.write_bytes(b"".join(np.kron(one, np.ones((2, 2), int)).astype(np.uint8).tobytes() for _, _, one in some))
        poses.write_text("\n".join(json.dumps({"at_ms": at, **pose}) for at, pose, _ in some) + "\n")
        got = list(read(greys, 320, 240, poses))
        assert len(got) == 60 and np.array_equal(got[5][2], some[5][2]) and got[5][0] == some[5][0]
    print("test: green")


def read(greys, wide, high, poses):
    with open(greys, "rb") as pictures, open(poses) as lines:
        for line in lines:
            grey = pictures.read(wide * high)
            if len(grey) < wide * high:
                return
            pose = json.loads(line)
            yield (pose or {}).get("at_ms", 0), pose if pose and pose.get("base_yaw") is not None else None, small(np.frombuffer(grey, np.uint8).astype(np.int64), wide, high)


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("greys", type=pathlib.Path)
    ask.add_argument("wide", type=int)
    ask.add_argument("high", type=int)
    ask.add_argument("poses", type=pathlib.Path)
    args = ask.parse_args()
    found = count(read(args.greys, args.wide, args.high, args.poses))
    if not found:
        sys.exit("NO RESULT: no two still pictures with the head moved between them")
    tell(found)


if __name__ == "__main__":
    main()
