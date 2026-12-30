#!/usr/bin/env python3
"""Row 3: the head swings to a face, goes back to its seat, and swings there again. Had it stayed where the last glance had left it, how many of the large moves would have been small?

    python3 -B -I stayed.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...     the bus's record, as for `there_and_back.py`
    python3 -B -I stayed.py --test

`gaze.rs` lets go of a face some seconds after the last talk, also of one still in view, so that nobody who sits there quietly is stared at, and the head goes back to where its seat points. Do people sit elsewhere, each glance is
a large move there and another back. For each large move to a face (`there_and_back.laid`) this takes where the front of the head came to, and where it had been at the end of the last face it followed, large or not:

- **the same place again:** less than 5 cm apart, so there'd have been no large move had it stayed; how long ago that was stands beside it
- **another place:** it'd have been a large move all the same
- **somebody else moved it in between,** an act or the thinking's thing by 5 cm or more: it wouldn't have stayed anyway
- **the first**

**Bar, before any run:** the same place again in half of them or more: then the way home is what makes the following restless. Under a third it isn't. *It can't say* whether staying would look better: a head that rests on somebody is a stare, and
that is the acts' and the gaze's to weigh. It prints counts: no word, no name, no place."""
import argparse, bisect, collections, datetime, math, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import how_big, restless, there_and_back  # noqa: E402
from there_and_back import FACE, OWN, THING  # noqa: E402

AGAIN, OTHER, ELSE, FIRST = "the same place again", "another place", "somebody else moved it in between", "the first"


def again(parts, moves, places):
    """[(what, how long ago the head had been at a face, s)] of each large move to a face."""
    times, out = [at for at, _ in places], []
    where = lambda at: places[min(bisect.bisect_left(times, at), len(places) - 1)][1]
    faces = [part for part in parts if part[2] == FACE]
    others = sorted([at for at, by, _, size, *_ in moves if by not in OWN and size >= how_big.SEEN_CM] + [at for at, _, (_, to) in there_and_back.laid(parts, moves) if to in (THING, there_and_back.ANEW)])
    ends = [(at, at + took) for at, by, _, _, _, _, took in moves if by in OWN]
    # A face may be followed for a glance and the head comes there only behind it: where the move under way then ended.
    came = [(until, where(max([until] + [end for at, end in ends if at <= until + 0.3 and end >= until]))) for _, until, *_ in faces]
    for at, took, (_, to) in there_and_back.laid(parts, moves):
        if to != FACE:
            continue
        had = [one for one in came if one[0] < at - 0.3]
        # The glance it goes with may have begun before the head moved.
        now = [since for since, until, *_ in faces if since - 0.3 <= at and until >= at - there_and_back.NEAR_S]
        had = [one for one in had if not now or one[0] < max(now)]
        if not had:
            out.append((FIRST, None))
            continue
        since, place = had[-1]
        what = ELSE if any(since < other < at for other in others) else AGAIN if math.dist(where(at + took), place) < how_big.SEEN_CM else OTHER
        out.append((what, at - since))
    return out


def show(found, seconds):
    many, hours = collections.Counter(what for what, _ in found), max(seconds, 1e-9) / 3600
    print(f"joints for {seconds / 60:.1f} min · large moves to a face: {len(found)}, {len(found) / hours:.0f} an hour\n\n| it came to | moves | of 100 | since it had last been at a face, s, the middle | nine in ten under |\n|---|---:|---:|---:|---:|")
    for what, n in many.most_common():
        ago = sorted(s for one, s in found if one == what and s is not None)
        print(f"| {what} | {n} | {100 * n / len(found):.0f} | " + (f"{statistics.median(ago):.0f} | {ago[int(0.9 * (len(ago) - 1))]:.0f} |" if ago else "– | – |"))
    print("\n**The same place again: " + f"{many[AGAIN]} of {len(found)}, bar half: " + ("too few to say**" if len(found) < 10 else "held, it's the way home**" if many[AGAIN] * 2 >= len(found) else "missed, it isn't**" if many[AGAIN] * 3 < len(found) else "between, no verdict**"))


def test():
    glance = lambda n: 0 <= n % 100 < 5 and n >= 100
    parts = there_and_back.followed([(n * 200, how_big.GAZE, {"thing": None, "face": {"x": 0} if glance(n) else None}) for n in range(600)])
    assert sum(part[2] == FACE for part in parts) == 5
    # It swings to 8 at 20 s and home again by 30; again to 8; to 20; at 70 s an act moves it; to 20 once more.
    line = [(0, 0), (20, 0), (21, 8), (24, 8), (30, 0), (40, 0), (41, 8), (44, 8), (50, 0), (60, 0), (61, 20), (64, 20), (68, 0), (70, 0), (71, 9), (74, 0), (80, 0), (81, 20), (84, 20), (90, 0), (100, 0), (101, 20), (120, 20)]
    there = lambda at: next(y0 + (y1 - y0) * (at - x0) / (x1 - x0) for (x0, y0), (x1, y1) in zip(line, line[1:]) if x0 <= at <= x1)
    places = [(n / 10, (there(n / 10), 0, 0)) for n in range(1200)]
    move = lambda at, by=how_big.UNTOLD: (at, by, "x", 8, 8, 9, 1.0)
    found = again(parts, [move(20), move(40), move(60), move(70, "thought"), move(80), move(100)], places)
    assert [what for what, _ in found] == [FIRST, AGAIN, OTHER, ELSE, AGAIN], found
    assert 18 < found[1][1] < 20.1
    show(found * 3, 120)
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
    show(again(there_and_back.followed(found), moves, [(at, how_big.front(counts)[0]) for at, counts in how_big.joints(found)]), seconds)


if __name__ == "__main__":
    main()
