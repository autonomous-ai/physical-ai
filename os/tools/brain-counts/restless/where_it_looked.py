#!/usr/bin/env python3
"""What does a cat find in a room where nothing happens? (the PM, 29 Dec, 13:17). My guess: it is drawn by what it has seen least of. The lamp keeps every place it has written down, with its pose and when it last looked
(`describe.rs`, `Place`), and tells the thinking none of it. Before that is built: is there more to find where it hasn't looked for longer?

    python3 -B where_it_looked.py --bus BUS... --record RECORD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B where_it_looked.py --test

BUS: files or folders with `body/joint_states`. RECORD: the folder with `day.*.jsonl`. No model, no word, nothing written.
- **A look**: the head rests for three seconds or more. *The same place* is one that its move shifted by at most 5 of 100 of the picture (`Pose::moved`, `SAME_PLACE`), as the lamp has it.
- **Away for**: from when it last left that place to this look. *Never*: not since the record begins.
- **A find**: its second look told a thing or the light as different there, between the look's begin and a minute after its end, and what it was held against is between half and twice as old as the time away.
  The first look at a place can find nothing: there is nothing to hold it against.

**Set before the run.** Of looks at a place away for ten minutes or more, at least twice as many find something as of those away for under two minutes, and at least one in ten does: then "where it hasn't looked for long" is a fact worth
telling, and I build that. Else my guess is wrong, and it isn't built. Under twenty looks in either row: too few. Beside it, how many places it knows in an hour: with three or fewer there is nowhere to be curious about."""
import argparse
import collections
import datetime
import math
import os
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import how_big  # noqa: E402
import beside_a_reader as reader  # noqa: E402
import why_it_moved as why  # noqa: E402
from with_me import ZONE, moments  # noqa: E402

restless, idle = how_big.restless, how_big.idle
SOURCE = HERE.parents[2] / "crates"
SAME, REST_S, AFTER_S, EVERY_S = 0.05, 3, 60, 10
ROWS = ((120, "under 2 min"), (600, "2 to 10 min"), (math.inf, "10 min or more"))
AGE = re.compile(r"you looked where you had looked (\d+) (s|min|h)\b[^:]*?before, and this is different there now: (\"[^\"]*\")")
UNIT = {"s": 1, "min": 60, "h": 3600}


def turn():
    """Half the picture's width and height, in counts, from the lamp's own source."""
    for path in SOURCE.rglob("*.rs"):
        found = re.search(r"const CAMERA_TURN: \[\w+; 2\] = \[([\d.]+), *([\d.]+)\]", path.read_text(encoding="utf-8"))
        if found:
            return float(found[1]), float(found[2])
    raise SystemExit("no CAMERA_TURN in the source")


def moved(one, other, half):
    """`Pose::moved`, in counts: base_yaw, shoulder, elbow, head_roll, head_pitch by name."""
    aim = lambda pose: (pose["base_yaw"], pose["head_pitch"] + pose["shoulder"] - pose["elbow"])
    shares = [abs(a - b) / (2 * size) for a, b, size in zip(aim(one), aim(other), half)]
    return max(shares + [abs(one[name] - other[name]) / (2 * half[1]) for name in ("shoulder", "elbow", "head_roll", "head_pitch")])


def looks(path, half):
    """[[begin, end, pose, away s or None]] of `path`, [(s, pose)]."""
    rests, start = [], 0
    for n in range(1, len(path) + 1):
        if n == len(path) or moved(path[start][1], path[n][1], half) > SAME or path[n][0] - path[n - 1][0] > 5:
            if path[n - 1][0] - path[start][0] >= REST_S:
                rests.append([path[start][0], path[n - 1][0], path[start][1], None])
            start = n
    for n, look in enumerate(rests):
        before = next((old for old in reversed(rests[:n]) if moved(old[2], look[2], half) <= SAME), None)
        look[3] = look[0] - before[1] if before else None
    return rests


def finds(found):
    """[(s, age s)] of each thing or light told as different, once."""
    out, told = [], set()
    for one in found:
        lines = AGE.findall(one["messages"][-1][1])
        for number, unit, words in lines:
            if words not in told and not set(re.findall(r"[a-z]+", words.lower())) & why.differs.SOMEBODY:
                out.append((one["at"] / 1000, int(number) * UNIT[unit]))
        told = {words for *_, words in lines}
    return out


def count(rests, found):
    table, used = {name: [0, 0] for _, name in ROWS}, set()
    for begin, end, _, away in rests:
        if away is None:
            continue
        row = table[next(name for most, name in ROWS if away < most)]
        hit = next((n for n, (at, age) in enumerate(found) if n not in used and begin <= at <= end + AFTER_S and away / 2 <= age <= 2 * away + EVERY_S), None)
        used |= {hit} if hit is not None else set()
        row[0], row[1] = row[0] + 1, row[1] + (hit is not None)
    return table, len(found) - len(used)


def places(rests, half):
    """In the middle of the hours with ten looks or more, how many places it looked at."""
    hours, many = collections.defaultdict(list), []
    for look in rests:
        hours[int(look[0] // 3600)].append(look[2])
    for its in hours.values():
        kinds = []
        for pose in its:
            if all(moved(pose, kind, half) > SAME for kind in kinds):
                kinds.append(pose)
        if len(its) >= 10:
            many.append(len(kinds))
    return sorted(many)


def tell(rests, table, rest, many):
    print("| away from that place for | looks | something was different | of 100 |\n|---|---:|---:|---:|")
    for name, (n, hits) in table.items():
        print(f"| {name} | {n} | {hits} | {100 * hits / n if n else 0:.0f} |")
    print(f"| never there before | {sum(look[3] is None for look in rests)} | - | - |")
    print(f"\nfinds that fit no look: {rest} · places in an hour, each hour: {', '.join(map(str, many)) or 'none with ten looks'}")
    (few, a), (_, _), (long, b) = table.values()
    if few < 20 or long < 20:
        return print("too few")
    good = b / long >= 0.1 and b / long >= 2 * a / few
    return print("there is more to find where it hasn't looked for long: worth telling" if good else "my guess is wrong: not built")


def test():
    half = turn()
    assert half[0] > half[1] > 100, half
    pose = lambda yaw: {"base_yaw": yaw, "shoulder": 0, "elbow": 0, "head_roll": 0, "head_pitch": 0}
    wide = 2 * half[0]
    assert abs(moved(pose(0), pose(wide / 10), half) - 0.1) < 1e-9
    # At the desk for 20 s, at the door for 20 s, back at the desk, the door again after a quarter of an hour.
    path = [(s, pose(wide / 2 if 20 <= s < 40 or s >= 940 else 0)) for s in range(960)]
    rests = looks(path, half)
    assert [(look[0], look[1], look[3]) for look in rests] == [(0, 19, None), (20, 39, None), (40, 939, 21), (940, 959, 901)], rests
    told = 'you looked where you had looked 15 min before, and this is different there now: "a red box"'
    page = lambda at, text: {"at": at * 1000, "messages": [("user", text)]}
    found = finds([page(945, told), page(950, told), page(955, told.replace("a red box", "the man leans forward"))])
    assert found == [(945, 900)], found
    table, rest = count(rests, found)
    assert table == {"under 2 min": [1, 0], "2 to 10 min": [0, 0], "10 min or more": [1, 1]} and rest == 0, table
    assert places(rests * 3, half) == [2]
    tell(rests, table, rest, [2])
    tell(rests, {"a": [40, 2], "b": [1, 0], "c": [30, 6]}, 0, [2])
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--record")
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="12:38")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end, half = ms(given.begin), ms(given.to), turn()
    restless.TOPICS = (how_big.JOINTS,)
    files = [os.path.join(one, name) for one in given.bus if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.bus if os.path.isfile(one)]
    joints = how_big.joints(sorted((row for file in files for row in restless.rows(file) if begin <= row[0] < end), key=lambda row: row[0]))
    if not joints:
        sys.exit("no body/joint_states in that time")
    # Twice a second is enough for where it rests.
    path, last = [], 0
    for at, counts in joints:
        if at - last >= 0.5:
            path.append((at, dict(zip(idle.JOINTS, counts))))
            last = at
    rests = looks(path, half)
    return tell(rests, *count(rests, finds(moments(given.record, begin, end))), places(rests, half))


if __name__ == "__main__":
    main()
