#!/usr/bin/env python3
"""`room` is to say what the lamp knows of its place, a line a thing with its direction, and only what's new to it begins a thought (the PM, 8250042919 on #13331). Would a direction do? By the lamp's own record; no model is asked, no word of anybody's is printed.

    known_by_direction.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --bus FILE...      body/joint_states; RECORD with as much of the day before it as there is
    known_by_direction.py --test

What `room` would hold of a direction is taken to be what the *last* look there had said, whole: a look whose picture lay less than so much beside this one (`Pose::moved`, a part of the picture's width).
**1. Does it know the corner?** Of the looks that had no older picture beside them, which today begin "a place": how many had such a look at all, and how old it was in the middle.
**2. Does it hide what's new?** Of the things that a look over two pictures called `new`: how many had the last look there named already. `room` would call those known, and no thought would begin. Each may be a cup that had stood there all along and that the look was wrong about, or one that's lost by it: the
script can't say which, so each counts as lost.
**3. Does it know what's gone?** Of those called `gone`: how many had the last look there named. The others `room` never had, and couldn't say that they went.

**Bars, set on 31 December, 16:27, before any run:** a direction will do at that width if it knows at least 9 of 10 of the corners and hides none of the new things. Under ten new things: no verdict on the second."""
import collections, sys  # noqa: E401

import interested
import what_it_sees as sees
import what_was_lost as lost
import whose_new_place as whose
from interested import fields, is_known, words

WIDTHS, FEW = (0.05, 0.10, 0.20, 0.50), 10


def last_there(look, before, pose_of, width):
    """The newest whole look before this one's picture that lay less than `width` beside it; None if there is none."""
    now = pose_of(look)
    if now is None:
        return None
    for other in reversed(before):
        said, pose = fields(other["text"]), pose_of(other)
        if said.get("seen") and pose and whose.moved(pose, now) < width:
            return other
    return None


def count(looks, times, poses, inside):
    """{width: {"corner": [ms old or None], "new": [named already?, None where nothing is known there], "gone": the same}}"""
    at = {id(look): whose.pose_at(times, poses, look["taken"]) for look in looks}
    pose_of = lambda look: at[id(look)]  # noqa: E731
    out = {width: collections.defaultdict(list) for width in WIDTHS}
    for look in looks:
        if not inside(look["at"]) or pose_of(look) is None:
            continue
        # What had been written by the time this picture was taken.
        before = [other for other in looks if other["ended"] <= look["taken"]]
        said = fields(look["text"])
        found = interested.the_find(look["text"])
        kind = (said.get("thing", "").strip().lower().split() or [""])[0].strip("*,.:")
        for width in WIDTHS:
            there = last_there(look, before, pose_of, width)
            if look["new"] == "never seen":
                out[width]["corner"].append(None if there is None else look["taken"] - there["taken"])
            elif found and found[0] == "new or gone" and found[1] and kind in ("new", "gone"):
                out[width][kind].append(None if there is None else is_known(found[1], [words(fields(there["text"])["seen"])]))
    return out


def tell(out):
    print("| beside it by less than | corners with no older picture | known | how long ago, the middle | things called new | named there already | called gone | named there |\n|---:|---:|---:|---:|---:|---:|---:|---:|")
    said = {}
    for width in WIDTHS:
        corner, new, gone = (out[width][name] for name in ("corner", "new", "gone"))
        old = sorted(ms for ms in corner if ms is not None)
        hidden = sum(one is True for one in new)
        print(f"| {width:.0%} | {len(corner)} | {len(old)} | " + (f"{old[len(old) // 2] / 60_000:.1f} min" if old else "–") + f" | {len(new)} | {hidden} | {len(gone)} | {sum(one is True for one in gone)} |")
        knows = bool(corner) and 10 * len(old) >= 9 * len(corner)
        said[width] = ("knows the corners" if knows else "doesn't know them") + ", " + ("too few new things" if len(new) < FEW else "hides none" if not hidden else f"HIDES {hidden}")
    print("\n" + "\n".join(f"- {width:.0%}: {word}" for width, word in said.items()))
    return said


def test():
    look = lambda at, new, text, turned=0.0: ({"taken": at, "at": at + 100, "ended": at + 1_000, "new": new, "text": text}, (at, {**dict.fromkeys(whose.NAMES, 0.0), "base_yaw": turned * whose.WIDE}))  # noqa: E731
    yes = "changed: yes\nthing: {}\nwho: no\nseen: a desk"
    both = [look(1_000, "never seen", "seen: A desk with a red cup."), look(10_000, "another", yes.format("new, a parcel")), look(20_000, "another", yes.format("new, a red cup")), look(30_000, "never seen", "seen: a desk, a red cup, a parcel", 0.08),
            look(40_000, "another", yes.format("gone, the parcel"), 0.08), look(50_000, "never seen", "seen: a window", 0.9), look(60_000, "another", yes.format("moved, the window"), 0.9)]
    looks, (times, poses) = [one for one, _ in both], zip(*(pose for _, pose in both))
    out = count(looks, list(times), list(poses), lambda at: at > 5_000)
    # The parcel wasn't there. The cup had been, and the look behind it said only "a desk": then `room` has it no more, and it is new.
    assert out[0.05]["new"] == [False, False] and out[0.05]["corner"] == [None, None] and out[0.05]["gone"] == [True], out[0.05]
    assert out[0.10]["corner"] == [10_000, None] and out[0.50]["corner"] == [10_000, None]
    cup = [look(1_000, "never seen", "seen: A desk with a red cup."), *(look(at, "another", yes.format("new, a red cup") + " with a red cup") for at in range(10_000, 120_000, 10_000))]
    looks, (times, poses) = [one for one, _ in cup], zip(*(pose for _, pose in cup))
    assert tell(count(looks, list(times), list(poses), lambda at: True))[0.05] == "doesn't know them, HIDES 11"
    # One that hasn't ended as the picture is taken is known to nobody.
    assert count([{**looks[0], "ended": 15_000}, looks[1]], list(times), list(poses), lambda at: at > 5_000)[0.05]["new"] == [None]
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if any(name not in sys.argv for name in ("--from", "--to", "--bus")) or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    _, looks = lost.the_thoughts(sys.argv[1])
    _, times, poses = whose.read(sys.argv[sys.argv.index("--bus") + 1:], set())
    if not times or not looks:
        raise SystemExit(f"NO RESULT: {len(looks)} looks, {len(times)} readings of all five joints")
    first = min(times)
    print(f"{len(looks)} looks in the record, {sum(first <= look['taken'] < since for look in looks)} before the hour with a stand of the head\n")
    tell(count(sorted(looks, key=lambda look: look["taken"]), times, poses, lambda at: since <= at < until))


if __name__ == "__main__":
    main()
