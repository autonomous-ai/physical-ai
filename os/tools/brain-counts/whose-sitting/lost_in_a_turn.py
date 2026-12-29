#!/usr/bin/env python3
"""Does a face keep its number while the lamp turns its own head? From a day's looks and joints. No model, no name, no picture.

    lost_in_a_turn.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with humans/faces/tracked and body/joint_states
    lost_in_a_turn.py --test

`by_the_place.py` began with visits that had begun, and for a third of them nobody could tell how the head had stood (#13122, 29 Dec). This begins with the faces: every `WINDOW` ms, each near face in the picture, and what became of it at the
window's end.
- *a turn*: the base went `TURNED` degrees or more within the window; *still*: less than `STILL`; between the two, or where the joints weren't read for `FRESH` ms, it isn't counted
- only a face that ought still to be there: where it was, less what the base turned (half the picture is `HALF` degrees), is well inside the picture (`EDGE`). Whoever is turned out of the picture is lost to nobody's fault
- *kept*: the same number, or one there at the end that says it follows it. *Another number at its place*: no such one, and a face that came after this one was last seen, within its own width of where it ought to be, one to one. *More than one could be it*: two new
  faces for one, or one for two. *Nobody there*: none of these; they turned away, went, or weren't seen. No look at all in the last half second: not known

Bar, set before the run, over fifty faces each at least: of those still there (kept, or another number at their place), **another number comes three times as often in a turn as standing still.** Held: the eyes lose people as the lamp moves, and that is
theirs to mend; a calmer lamp helps until then. Missed: the turn isn't it.

*Learn on #13122, 29 Dec:* up to 18:24 a face that came while the old one was still in view counted as its other number, one new face could stand for two, and a follower that was gone by the end as "kept". The runs named below are from before that.
**First run, 10:45 to 14:53: held,** 13 of 100 in a turn and 2 standing still. By the code (`Ids::of` in `pai-eyes`' `bus_out.rs`) a number is lost in two ways, so of each other number, how long the face hadn't been seen:
- *over `KEPT` ms*: the eyes let go of a number unseen for that long, however well the place would fit. A turn in which the face isn't found for longer loses it
- *sooner*: the number was still held, and the place, less the turn, didn't fit. Then the reckoning of the turn is what to look at; it also isn't done where either look doesn't know how the head stood
What is behind more than half, of ten in a turn and more, is what to mend first. **Second run: sooner, 12 of 17.** So for each of those, reckoned as the eyes do (`picture_moved`, across and up and down, by the joints read nearest to each of the two looks): the old box moved by the turn, and how much
it shares with the new one (`SAME`, their own bound):
- *it fits, and as it stood it didn't*: the turn wasn't taken off, or by a reading of another moment. That is mended by knowing how the head stood at every look
- *it fits as it stood too*: something else gave the new number
- *it doesn't fit even so*: more than reckoning is missing, or it is somebody else. **Third run: 11 of 12 are these**
A look is told some time after its picture was taken. How long is read from the faces that *kept* their number while the head moved (`MOVING` degrees and more from one look to the next): by which delay of the joints' reading do they move least against what the
turn says (`delay_of`). Then the same again for those that didn't fit, with that delay: *it fits by then*, or it's off *across*, *up and down*, or *both*, by more than half its own width or height.
"""
import argparse, bisect, collections, datetime, math, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

FACES, WINDOW, TURNED, STILL, FRESH, EDGE, NEAR, KEPT, SAME, HIGH, MOVING = "humans/faces/tracked", 3_000, 10, 3, 300, 0.05, 0.15, 1_500, 0.2, 555 * 360 / 4096, 2
FITS = ("it fits, and as it stood it didn't", "it fits as it stood too", "it doesn't fit even so", "how the head stood isn't known here either")
WHAT = ("kept", "another number at its place", "more than one could be it", "nobody there")


def aim_of(body):
    """Which way the camera points, across and down, in degrees, as `pai-eyes` reads it (`full_look.rs`)."""
    where = dict(zip(body.get("name") or [], body.get("position") or []))
    if not {"base_yaw", "head_pitch", "shoulder", "elbow"} <= where.keys():
        return None
    return math.degrees(where["base_yaw"]), math.degrees(where["head_pitch"] + where["shoulder"] - where["elbow"])


def shared(one, other):
    """How much of the two boxes together both have: `overlap` in `bus_out.rs`."""
    across = min(one["xmax"], other["xmax"]) - max(one["xmin"], other["xmin"])
    down = min(one["ymax"], other["ymax"]) - max(one["ymin"], other["ymin"])
    both = max(across, 0) * max(down, 0)
    area = lambda box: (box["xmax"] - box["xmin"]) * (box["ymax"] - box["ymin"])  # noqa: E731
    return both / max(area(one) + area(other) - both, 1e-9)


def count(rows, lost=None):
    """`lost`: a list that gets each near face not kept, for `where_lost.py`: (what became of it, how the head was, its number, when it was last seen, when the new one came or none, the window's end)."""
    joints = [(at, turn) for at, topic, body in rows if topic == ot.JOINTS and (turn := ot.base_of(body)) is not None]
    looks = [(at, {one["id"]: one for one in body.get("faces") or [] if one.get("id")}) for at, topic, body in rows if topic == FACES]
    aims = [(at, aim) for at, topic, body in rows if topic == ot.JOINTS and (aim := aim_of(body)) is not None]

    def aim_at(at):
        n = bisect.bisect_left(aims, (at,))
        near = min(aims[max(n - 1, 0):n + 1], key=lambda one: abs(one[0] - at), default=None)
        return near[1] if near and abs(near[0] - at) <= FRESH else None

    def off(old, when, it, then, delay):
        """How far a box is from where the turn between the two looks would have put it, across and down, as shares of its own width and height; and how far the head turned across, in degrees."""
        was, now = aim_at(when - delay), aim_at(then - delay)
        if was is None or now is None:
            return None
        across, down = (was[0] - now[0]) / (2 * ot.HALF), (was[1] - now[1]) / (2 * HIGH)
        return ((it["xmin"] + it["xmax"] - old["xmin"] - old["xmax"]) / 2 - across) / (it["xmax"] - it["xmin"]), ((it["ymin"] + it["ymax"] - old["ymin"] - old["ymax"]) / 2 - down) / (it["ymax"] - it["ymin"]), was[0] - now[0]

    def delay_of():
        pairs = [(old, when, some[face], then) for (when, faces), (then, some) in zip(looks, looks[1:]) if then - when <= KEPT for face, old in faces.items() if face in some]
        moving = [one for one in pairs if (now := off(one[0], one[1], one[2], one[3], 0)) and abs(now[2]) >= MOVING]
        least = {}
        for delay in range(0, 501, 50):
            far = sorted(abs(one[0]) for old, when, it, then in moving if (one := off(old, when, it, then, delay)))
            least[delay] = far[len(far) // 2] if far else 9.0
        best = min(least, key=least.get)
        return best, len(moving), least[0], least[best]
    did = collections.Counter()
    late, moving, least_now, least_then = delay_of()
    did["late", late], did["moving"], did["off now"], did["off then"] = 1, moving, least_now, least_then

    def fits(face, when, new, how):
        """The face as it was last seen, and the new one as it came."""
        old, it = next(some[face] for then, some in looks[bisect.bisect_left(times, when):] if then == when and face in some), next(some[new] for then, some in looks[bisect.bisect_left(times, came[new]):] if new in some)
        was, now = aim_at(when), aim_at(came[new])
        if was is None or now is None:
            return "how the head stood isn't known here either"
        across, down = (was[0] - now[0]) / (2 * ot.HALF), (was[1] - now[1]) / (2 * HIGH)
        moved = {"xmin": old["xmin"] + across, "xmax": old["xmax"] + across, "ymin": old["ymin"] + down, "ymax": old["ymax"] + down}
        if shared(moved, it) < SAME and (far := off(old, when, it, came[new], late)):
            wide, high = abs(far[0]) > 0.5, abs(far[1]) > 0.5
            did["later", "off both ways" if wide and high else "off across" if wide else "off up and down" if high else "it fits by then", how] += 1
        return FITS[2] if shared(moved, it) < SAME else FITS[1] if shared(old, it) >= SAME else FITS[0]
    times, came = [at for at, _ in looks], {}
    for at, faces in looks:
        for face in faces:
            came.setdefault(face, at)
    until = 0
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
        # At the end of it: the last half second of the window, as one look can miss a face.
        ends = looks[bisect.bisect_left(times, until - 500):end]
        if not ends:
            did["windows without a look at their end"] += 1
            continue
        did["windows", how] += 1
        later = {face: one for _, some in ends for face, one in some.items()}
        # What each said last of whom it follows: the eyes end a link once the old one is there again. Whoever goes on as one who was there at the start is theirs, and nobody's new number.
        before = {face: one.get("follows") for _, some in looks[n:end] for face, one in some.items()}
        goes_on, theirs = set(later), set(later) & set(faces)
        for last_one in later:
            face, chain = last_one, {last_one}
            while (face := before.get(face)) and face not in chain:
                chain.add(face)
            goes_on |= chain
            if chain & set(faces):
                theirs.add(last_one)
        gone, pairs = [], []
        for one in near:
            where = (one["xmin"] + one["xmax"]) / 2 - (turns[-1] - turns[0]) / (2 * ot.HALF)
            if not EDGE < where < 1 - EDGE:
                did["turned out of the picture", how] += 1
            elif one["id"] in goes_on:
                did[WHAT[0], how] += 1
            else:
                seen = max(when for when, some in looks[n:end] if one["id"] in some)
                gone.append((one["id"], seen))
                pairs += [(one["id"], face) for face, it in later.items() if face not in theirs and came[face] > seen and abs((it["xmin"] + it["xmax"]) / 2 - where) <= one["xmax"] - one["xmin"]]
        for face, seen in gone:
            new = [other for old, other in pairs if old == face]
            if lost is not None:
                sure = len(new) == 1 and sum(other == new[0] for _, other in pairs) == 1
                lost.append((WHAT[3] if not new else WHAT[1] if sure else WHAT[2], how, face, seen, came[new[0]] if sure else None, until))
            if not new:
                did[WHAT[3], how] += 1
            elif len(new) > 1 or sum(other == new[0] for _, other in pairs) > 1:
                did[WHAT[2], how] += 1
            else:
                did[WHAT[1], how] += 1
                if came[new[0]] - seen <= KEPT:
                    did[fits(face, seen, new[0], how), how] += 1
                did["unseen for longer than it is held" if came[new[0]] - seen > KEPT else "still held, and the place didn't fit", how] += 1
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
    print("\n| · still held: with the turn taken off its place | in a turn | still |\n|---|---:|---:|")
    for way in FITS:
        print(f"| {way} | {did[way, 'in a turn']} | {did[way, 'still']} |")
    late = next(delay for what, delay in ((key[0], key[1]) for key in did if isinstance(key, tuple) and key[0] == "late"))
    print(f"\n- a look is told {late} ms after its picture, by {did['moving']} faces that kept their number as the head moved: off by {did['off then']:.2f} of their width in the middle, {did['off now']:.2f} without that delay")
    print("\n| · those that didn't fit even so, with that delay | in a turn | still |\n|---|---:|---:|")
    for way in ("it fits by then", "off across", "off up and down", "off both ways"):
        print(f"| {way} | {did['later', way, 'in a turn']} | {did['later', way, 'still']} |")
    every, most = sum(did[way, "in a turn"] for way in ways), max(ways, key=lambda way: did[way, "in a turn"])
    print(f"\n- in a turn, more than half: {'too few to say' if every < 10 else most if did[most, 'in a turn'] * 2 > every else 'neither'}")
    print(f"- not counted: {did['windows between the two']} windows between the two, {did['windows not known']} in which the joints weren't read, {did['windows without a look at their end']} without a look at their end")
    there = {how: did[WHAT[0], how] + did[WHAT[1], how] for how in ("in a turn", "still")}
    other = {how: did[WHAT[1], how] for how in there}
    share = {how: 100 * other[how] / there[how] if there[how] else 0 for how in there}
    verdict = "too few to say" if min(there.values()) < 50 else "held" if other["in a turn"] * there["still"] >= 3 * other["still"] * there["in a turn"] and other["in a turn"] else "**missed**"
    print(f"- another number, of those still there: {share['in a turn']:.0f} of 100 in a turn, {share['still']:.0f} standing still · bar three times as often: {verdict}")


def test():
    s = 1000

    def day(base, *faces, told=0):
        """`base(ms)` in degrees; `faces`: number, where in the room by `ot.HALF`, from when to when."""
        rows = [(at, ot.JOINTS, {"name": ["base_yaw", "head_pitch", "shoulder", "elbow"], "position": [math.radians(base(at)), 0.0, 0.0, 0.0]}) for at in range(0, 7 * s, 80)]
        for at in range(0, 7 * s, 250):
            there = [{"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.2, "ymax": 0.4, "follows": (follows or [None])[0]} for face, x, follows in ((face, 0.5 + (room - base(at)) / (2 * ot.HALF), follows) for face, room, since, until, *follows in faces if since <= at < until) if 0 < x < 1]
            rows.append((at + 5 + told, FACES, {"faces": there}))
        first[:] = sorted(rows, key=lambda row: row[0])
        return count(first)
    first = []
    turn = lambda at: 0.0 if at < 1 * s else min((at - s) / 50, 30.0)  # noqa: E731
    did = day(turn, ("a", 10, 0, 7 * s), ("b", 20, 0, 1200), ("c", 20, 1500, 7 * s))
    assert (did["kept", "in a turn"], did["another number at its place", "in a turn"], did["windows", "in a turn"]) == (1, 1, 1), did
    assert did["still held, and the place didn't fit", "in a turn"] == 1, did
    assert did[FITS[0], "in a turn"] == 1, did
    did = day(turn, ("b", 20, 0, 1200), ("c", 30, 1500, 7 * s))
    assert did[FITS[2], "in a turn"] == 1, "ten degrees beside it"
    # A look is told 200 ms late: found by a head that goes to and fro, as at an even pace every delay fits alike.
    did = day(lambda at: 20 * math.sin(at / 700), ("a", 10, 0, 7 * s), told=195)
    assert did["late", 200] == 1 and did["off then"] < did["off now"], did
    did = day(lambda at: 0.0, ("b", 20, 0, 1200), ("c", 20, 1500, 7 * s))
    assert did[FITS[1], "still"] == 1, did
    did = day(turn, ("b", 20, 0, 1200), ("c", 20, 2750, 7 * s))
    assert did["unseen for longer than it is held", "in a turn"] == 1, did
    did = day(lambda at: 0.0, ("a", 10, 0, 7 * s), ("b", 20, 0, 1200))
    assert (did["kept", "still"], did["nobody there", "still"], did["another number at its place", "still"], did["windows", "in a turn"]) == (2, 1, 0, 0), did
    did = day(turn, ("a", -60, 0, 7 * s))
    assert did["turned out of the picture", "in a turn"] == 1 and not did["nobody there", "in a turn"], did
    # Learn's cases: seen together they are two; one new face for two old ones; a follower gone by the end; no look at the end.
    did = day(turn, ("b", 20, 0, 1600), ("c", 26, 1100, 7 * s))
    assert (did[WHAT[1], "in a turn"], did[WHAT[3], "in a turn"]) == (0, 1), did
    did = day(turn, ("a", 17, 0, 1200), ("b", 23, 0, 1200), ("c", 20, 1500, 7 * s))
    assert (did[WHAT[1], "in a turn"], did[WHAT[2], "in a turn"]) == (0, 2), did
    did = day(turn, ("b", 20, 0, 1200), ("c", 20, 1500, 2200, "b"))
    assert (did[WHAT[0], "in a turn"], did[WHAT[3], "in a turn"]) == (0, 1), did
    did = day(turn, ("b", 20, 0, 1200), ("c", 20, 1500, 7 * s, "b"))
    assert did[WHAT[0], "in a turn"] == 1, did
    # Learn's next two: whoever goes on as one of them is no new number of the other; and a link that has ended is none.
    did = day(turn, ("a", 20, 0, 1200), ("b", 24, 0, 1200), ("c", 21, 1500, 7 * s, "a"))
    assert (did[WHAT[0], "in a turn"], did[WHAT[1], "in a turn"], did[WHAT[3], "in a turn"]) == (1, 0, 1), did
    rows = [(at, topic, {"faces": [{**one, "follows": one["follows"] if at < 1_700 else None} for one in body["faces"]]} if topic == FACES else body) for at, topic, body in first]
    did = count(rows)
    assert (did[WHAT[0], "in a turn"], did[WHAT[2], "in a turn"]) == (0, 2), did
    day(turn, ("b", 20, 0, 1200), ("c", 20, 1500, 7 * s, "b"))
    rows = [row for row in first if row[1] != FACES or not 2_400 <= row[0] <= 3_200]
    did = count(rows)
    assert did["windows without a look at their end"] == 1 and not did["windows", "in a turn"], did
    show(day(turn, ("a", 10, 0, 7 * s), ("b", 20, 0, 1200), ("c", 20, 1500, 7 * s)))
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
