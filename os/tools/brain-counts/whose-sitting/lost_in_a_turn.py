#!/usr/bin/env python3
"""Does a face keep its number while the lamp turns its own head? From a day's looks and joints. No model, no name, no picture.

    lost_in_a_turn.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with humans/faces/tracked and body/joint_states
    lost_in_a_turn.py --test

`by_the_place.py` began with visits that had begun, and for a third of them nobody could tell how the head had stood (#13122, 29 Dec). This begins with the faces: every `WINDOW` ms, each near face in the picture, and what became of it at the
window's end.
- *a turn*: the base went `TURNED` degrees or more within the window; *still*: less than `STILL`; between the two, or where the joints weren't read for `FRESH` ms, it isn't counted
- only a face that ought still to be there: where it was, less what the base turned (half the picture is `HALF` degrees), is well inside the picture (`EDGE`). Whoever is turned out of the picture is lost to nobody's fault
- *kept*: the same number, or one that says it follows it. *Another number at its place*: no such one, and a face the lamp hasn't had before within its own width of where it ought to be. *Nobody there*: neither; they turned away, went, or weren't seen

Bar, set before the run, over fifty faces each at least: of those still there (kept, or another number at their place), **another number comes three times as often in a turn as standing still.** Held: the eyes lose people as the lamp moves, and that is
theirs to mend; a calmer lamp helps until then. Missed: the turn isn't it.

**First run, 10:45 to 14:53: held,** 13 of 100 in a turn and 2 standing still. By the code (`Ids::of` in `pai-eyes`' `bus_out.rs`) a number is lost in two ways, so of each other number, how long the face hadn't been seen:
- *over `KEPT` ms*: the eyes let go of a number unseen for that long, however well the place would fit. A turn in which the face isn't found for longer loses it
- *sooner*: the number was still held, and the place, less the turn, didn't fit. Then the reckoning of the turn is what to look at; it also isn't done where either look doesn't know how the head stood
What is behind more than half, of ten in a turn and more, is what to mend first.
"""
import argparse, bisect, collections, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

FACES, WINDOW, TURNED, STILL, FRESH, EDGE, NEAR, KEPT = "humans/faces/tracked", 3_000, 10, 3, 300, 0.05, 0.15, 1_500
WHAT = ("kept", "another number at its place", "nobody there")


def count(rows):
    joints = [(at, turn) for at, topic, body in rows if topic == ot.JOINTS and (turn := ot.base_of(body)) is not None]
    looks = [(at, {one["id"]: one for one in body.get("faces") or [] if one.get("id")}) for at, topic, body in rows if topic == FACES]
    times, came = [at for at, _ in looks], {}
    for at, faces in looks:
        for face in faces:
            came.setdefault(face, at)
    did, until = collections.Counter(), 0
    for n, (at, faces) in enumerate(looks):
        near = [one for one in faces.values() if one["ymax"] - one["ymin"] >= NEAR]
        if at < until or not near:
            continue
        until = at + WINDOW
        end = bisect.bisect_right(times, until)
        first = bisect.bisect_right(joints, (at, float("inf"))) - 1
        last = bisect.bisect_right(joints, (until, float("inf")))
        between = joints[max(first, 0):last]
        gaps = [after - before for (before, _), (after, _) in zip(between, between[1:])]
        if first < 0 or at - between[0][0] > FRESH or until - between[-1][0] > FRESH or max(gaps, default=0) > FRESH:
            did["windows not known"] += 1
            continue
        turns = [turn for _, turn in between]
        far = max(turns) - min(turns)
        how = "in a turn" if far >= TURNED else "still" if far < STILL else None
        if how is None:
            did["windows between the two"] += 1
            continue
        did["windows", how] += 1
        # At the end of it: the last half second of the window, as one look can miss a face.
        ends = looks[bisect.bisect_left(times, until - 500):end]
        later = {face: one for _, some in ends for face, one in some.items()}
        follows = {(one.get("follows") or "") for _, some in looks[n:end] for one in some.values()}
        for one in near:
            where = (one["xmin"] + one["xmax"]) / 2 - (turns[-1] - turns[0]) / (2 * ot.HALF)
            if not EDGE < where < 1 - EDGE:
                did["turned out of the picture", how] += 1
                continue
            wide = one["xmax"] - one["xmin"]
            others = [came[face] for face, it in later.items() if came[face] > at and abs((it["xmin"] + it["xmax"]) / 2 - where) <= wide]
            another = bool(others)
            if another and one["id"] not in later and one["id"] not in follows:
                seen = max(when for when, some in looks[n:end] if one["id"] in some)
                did["unseen for longer than it is held" if min(others) - seen > KEPT else "still held, and the place didn't fit", how] += 1
            did[WHAT[0] if one["id"] in later or one["id"] in follows else WHAT[1] if another else WHAT[2], how] += 1
    return did


def show(did):
    print("| a near face that ought still to be there, 3 s later | in a turn | still |\n|---|---:|---:|")
    for what in WHAT:
        print(f"| {what} | {did[what, 'in a turn']} | {did[what, 'still']} |")
    print(f"| *turned out of the picture, not counted* | {did['turned out of the picture', 'in a turn']} | {did['turned out of the picture', 'still']} |")
    print(f"| *windows* | {did['windows', 'in a turn']} | {did['windows', 'still']} |")
    print("\n| another number, as the old one was | in a turn | still |\n|---|---:|---:|")
    ways = ("unseen for longer than it is held", "still held, and the place didn't fit")
    for way in ways:
        print(f"| {way} | {did[way, 'in a turn']} | {did[way, 'still']} |")
    every, most = sum(did[way, "in a turn"] for way in ways), max(ways, key=lambda way: did[way, "in a turn"])
    print(f"\n- in a turn, more than half: {'too few to say' if every < 10 else most if did[most, 'in a turn'] * 2 > every else 'neither'}")
    print(f"- not counted: {did['windows between the two']} windows between the two, {did['windows not known']} in which the joints weren't read")
    there = {how: did[WHAT[0], how] + did[WHAT[1], how] for how in ("in a turn", "still")}
    other = {how: did[WHAT[1], how] for how in there}
    share = {how: 100 * other[how] / there[how] if there[how] else 0 for how in there}
    verdict = "too few to say" if min(there.values()) < 50 else "held" if other["in a turn"] * there["still"] >= 3 * other["still"] * there["in a turn"] and other["in a turn"] else "**missed**"
    print(f"- another number, of those still there: {share['in a turn']:.0f} of 100 in a turn, {share['still']:.0f} standing still · bar three times as often: {verdict}")


def test():
    s = 1000

    def day(base, *faces):
        """`base(ms)` in degrees; `faces`: number, where in the room by `ot.HALF`, from when to when."""
        import math  # noqa: PLC0415
        rows = [(at, ot.JOINTS, {"name": ["base_yaw"], "position": [math.radians(base(at))]}) for at in range(0, 7 * s, 80)]
        for at in range(0, 7 * s, 250):
            there = [{"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.2, "ymax": 0.4} for face, x in ((face, 0.5 + (room - base(at)) / (2 * ot.HALF)) for face, room, since, until in faces if since <= at < until) if 0 < x < 1]
            rows.append((at + 5, FACES, {"faces": there}))
        return count(sorted(rows, key=lambda row: row[0]))
    turn = lambda at: 0.0 if at < 1 * s else min((at - s) / 50, 30.0)  # noqa: E731
    did = day(turn, ("a", 10, 0, 7 * s), ("b", 20, 0, 1200), ("c", 20, 1500, 7 * s))
    assert (did["kept", "in a turn"], did["another number at its place", "in a turn"], did["windows", "in a turn"]) == (1, 1, 1), did
    assert did["still held, and the place didn't fit", "in a turn"] == 1, did
    did = day(turn, ("b", 20, 0, 1200), ("c", 20, 2750, 7 * s))
    assert did["unseen for longer than it is held", "in a turn"] == 1, did
    did = day(lambda at: 0.0, ("a", 10, 0, 7 * s), ("b", 20, 0, 1200))
    assert (did["kept", "still"], did["nobody there", "still"], did["another number at its place", "still"], did["windows", "in a turn"]) == (2, 1, 0, 0), did
    did = day(turn, ("a", -60, 0, 7 * s))
    assert did["turned out of the picture", "in a turn"] == 1 and not did["nobody there", "in a turn"], did
    show(did)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ot.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    show(count(sorted((one for name in args.files for one in ot.messages(name, (FACES,)) if one[1] in (FACES, ot.JOINTS) and ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])))


if __name__ == "__main__":
    main()
