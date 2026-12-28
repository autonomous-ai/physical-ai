#!/usr/bin/env python3
"""Ten pictures go with a thought once 2 of 100 of a picture changed, and then the whole answer takes 2.4 to 2.7 s where it takes 2.0. How often was it the lamp's own head that moved?

    its_own_head.py RECORD BUS...     # RECORD: the folder with `day.*.jsonl`; BUS: `bus.jsonl`, packed or plain, of the same hours, with `body/joint_states`
    its_own_head.py --test

No model is asked, nothing is written; it prints counts and milliseconds alone.
Of the thoughts begun by the clock with no line heard, by how many pictures went along and what the joints did between the first of them and the last:
- *its head moved*: a still thing moved in the picture by more than 0.05 of its width (`SAME_PLACE`, which says today whether two pictures are of one place)
- *a little*: by 0.01 to 0.05. Its breath is there too
- *still*: under 0.01. What changed then was in the room, or the light
**Bar, before the run:** if its own head is the cause of 6 of 10 or more of those with eight pictures or more, a mend is worth it: a picture that changed because the head turned shows no movement in the room.
**Read, 29 Dec 02:04,** the hour alone of 28 December: 320 of 440, so 73 of 100, and 103 more with "a little"; with ten 2.4 s in the middle, with one or two 2.0. Another 759 had ten as a line was heard or something happened.
**Read, 05:10,** forty minutes alone on `5a6dec2bbd`, the calm build: its head had turned in 14 of 141, and "a little", its breath, in 126 more; still in 1."""
import bisect
import collections
import gzip
import json
import math
import pathlib
import re
import sys
import tempfile

import what_it_sees
from what_it_sees import with_me

LINE = re.compile(r"^Heard since the last moment:", re.M)
# How far a turn carries a still thing, across and up, from the middle to the edge, in the servos' counts (`head_settle.rs`, `CAMERA_TURN`).
CAMERA_TURN, COUNTS = (760, 555), 4_096 / math.tau
JOINTS = ("base_yaw", "shoulder", "elbow", "head_roll", "head_pitch")


def joints(paths):
    out = []
    for path in paths:
        path = pathlib.Path(path)
        for file in sorted(path.rglob("bus*.jsonl*")) if path.is_dir() else [path]:
            with open(file, "rb") as plain:
                packed = plain.read(2) == b"\x1f\x8b"
            opened = (gzip.open if packed else open)(file, "rt", errors="replace")
            with opened as lines:
                try:
                    for line in lines:
                        if '"body/joint_states"' not in line:
                            continue
                        try:
                            row = json.loads(line)
                        except ValueError:
                            continue
                        at, body = int(row.get("at") or 0), row.get("b") or {}
                        where = dict(zip(body.get("name") or [], body.get("position") or []))
                        if at and all(isinstance(where.get(name), (int, float)) for name in JOINTS):
                            out.append((at, [where[name] for name in JOINTS]))
                except EOFError:
                    pass
    return sorted(out)


def moved(one, other):
    """`Pose::moved`: the most a still thing moves in the picture, as a share of it."""
    yaw, *arm = (abs(b - a) for a, b in zip(one, other))
    aim = lambda pose: pose[4] + pose[1] - pose[2]
    return max([yaw * COUNTS / CAMERA_TURN[0], abs(aim(other) - aim(one)) * COUNTS / CAMERA_TURN[1]] + [turn * COUNTS / CAMERA_TURN[1] for turn in arm]) / 2


def count(found, stood):
    times, sums, took = [at for at, _ in stood], collections.Counter(), collections.defaultdict(list)
    for at, cause, moment, pictures, ms in found:
        if not times or not times[0] <= at <= times[-1]:
            continue        # another hour than the bus has
        size = "8 to 10" if len(pictures) >= 8 else "3 to 7" if len(pictures) > 2 else "1 or 2" if pictures else "none"
        if cause != "clock" or LINE.search(moment):
            why = "something happened, or a line was heard"
        else:
            run = [one for one in pictures if pictures[-1] - one < 5_000_000]
            since = at - (run[-1] - run[0]) // 1000 - 400 if run else at
            some = stood[bisect.bisect_left(times, since):bisect.bisect_right(times, at)]
            most = max((moved(some[0][1], one) for _, one in some), default=None)
            why = "the joints aren't told" if most is None else "its head moved" if most > 0.05 else "a little" if most > 0.01 else "still"
        sums[size, why] += 1
        took[size].append(ms)
    return sums, took


def thoughts(folder):
    asked, parts = {}, {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "asked" and row["facts"].get("round") == 1:
            messages = with_me.of(row, "words", "messages") or [{}]
            asked[row["id"]] = (row["at_ms"], row["facts"].get("cause"), with_me.told(messages[-1].get("content"), parts) or "", row["facts"].get("pictures") or [])
        elif row.get("by") == "stream" and row.get("what") == "answered" and row["id"] in asked:
            one = asked.pop(row["id"])
            yield (*one, row["at_ms"] - one[0])


def tell(sums, took):
    whys = ("its head moved", "a little", "still", "the joints aren't told", "something happened, or a line was heard")
    print("| pictures with it | thoughts | the whole answer, ms, the middle | " + " | ".join(whys) + " |\n|---|---:|---:|" + "---:|" * len(whys))
    for size in ("none", "1 or 2", "3 to 7", "8 to 10"):
        its = sorted(took[size])
        if its:
            print(f"| {size} | {len(its)} | {its[len(its) // 2]} | " + " | ".join(str(sums[size, why]) for why in whys) + " |")
    known = sum(sums["8 to 10", why] for why in whys[:3])
    if known:
        print(f"\nOf {known} with eight or more, by the clock and without a line, its own head: {100 * sums['8 to 10', whys[0]] / known:.0f} of 100 (bar 60), and with \"a little\" {100 * (sums['8 to 10', whys[0]] + sums['8 to 10', whys[1]]) / known:.0f}")


def test():
    still, turned = [0.0] * 5, [0.4, 0, 0, 0, 0]
    stood = [(1_000 + 100 * n, still) for n in range(40)] + [(5_000 + 100 * n, turned if n > 20 else still) for n in range(40)]
    run = [1_000_000 + 333_000 * n for n in range(10)]
    found = [(4_900, "clock", "", run, 2_500), (8_900, "clock", "", run, 2_600), (8_900, "change", "", run, 2_600), (4_900, "clock", "", run[:1], 2_000), (7_000_000, "clock", "", run, 1)]
    sums, took = count(found, stood)
    assert (sums["8 to 10", "still"], sums["8 to 10", "its head moved"], sums["1 or 2", "still"], sum(sums.values())) == (1, 1, 1, 4), sums
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder, "bus.jsonl")
        path.write_text(json.dumps({"at": 5, "t": "body/joint_states", "b": {"name": list(JOINTS), "position": still}}) + "\n")
        assert joints([folder]) == [(5, still)]
    tell(sums, took)
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(thoughts(sys.argv[1]), joints(sys.argv[2:])))
