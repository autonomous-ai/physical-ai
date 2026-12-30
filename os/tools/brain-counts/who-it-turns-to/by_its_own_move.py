#!/usr/bin/env python3
"""The lamp moves, and then somebody "looks at it" by their head. By where the face lies in the picture, by a picture taken in motion, or because it couldn't be measured before? (The PM, 8215322926 on #13196, 30 Dec.)

    by_its_own_move.py --day 2026-12-30 --from 14:40 --to 15:35 BUS...      topics: humans/faces/tracked body/joint_states
    by_its_own_move.py --test

Only glances that begin as Light's *the head came* (`glances.py`): the look before said no, or nothing, and this one says yes by the head. 60 degrees are allowed in the middle of the picture and up to 90 at its edge (`facing.rs`). By the look before and this one:
- *the place alone*: the turn from before would do at the new place, the new turn wouldn't at the old one
- *the turn alone*: the other way round
- *either*, *only both together*
- *not measured before*: too narrow a face, or partly out of the picture
Beside each: whether the lamp was moving as the picture was taken (a joint faster than `FAST`, the eyes' own bar for a sharp picture), and whether the turn *jumped*: within a second it is again as before, to `gl.STILL` degrees.
**Bar, set before the run,** over a hundred of these glances at least; more than one may hold:
- a third or more by *the place alone*: the mend is in the allowance by place
- a third or more where the turn jumped as the lamp moved, and the lamp moved in half as many again of all of them as by chance: a picture taken in motion says nothing new of a head
- a third or more *not measured before*: the first word on a head is where to look
What it can't say: whether somebody meant it, and what a camera on an arm that travels adds to the turn."""
import argparse, bisect, collections, datetime, sys  # noqa: E401

import glances as gl
import one_thing as ot

MIDDLE, EDGE = 60, 1.8      # `facing::MAX_YAW_DEG`, `EDGE_SCALE`
FAST = 25 * 2 * 3.14159265 / 4096       # `full_look::STILL_RADIANS_A_SECOND`
NEAR = 200
LEAST = 100
WHY = ("the place alone", "the turn alone", "either", "only both together", "not measured before")


def allowed(face):
    from_middle = min(abs(face["xmin"] + face["xmax"] - 1), 1)
    return min(MIDDLE * (1 + (EDGE - 1) * from_middle), 90)


def turn(face):
    return abs(face["yaw"]) * 57.29578 if isinstance(face.get("yaw"), (int, float)) else None


def why(before, now):
    if turn(before) is None or turn(now) is None:
        return WHY[4]
    by_turn, by_place = turn(now) <= allowed(before), turn(before) <= allowed(now)
    return WHY[2] if by_turn and by_place else WHY[1] if by_turn else WHY[0] if by_place else WHY[3]


def moving(rows):
    """(when a joint was read, whether one was moving)"""
    read = [(at, any(abs(one) > FAST for one in body.get("velocity") or [] if isinstance(one, (int, float)))) for at, topic, body in rows if topic == ot.JOINTS]
    times = [at for at, _ in read]

    def at_picture(at):
        near = [one for one in read[max(bisect.bisect_left(times, at) - 1, 0):][:2] if abs(one[0] - at) <= NEAR]
        return min(near, key=lambda one: abs(one[0] - at))[1] if near else None
    return at_picture


def count(rows):
    """({why: Counter of n, moving, jumped, jumped as it moved}, looks at a face with the lamp moving, and all those known)"""
    out, chance = collections.defaultdict(collections.Counter), collections.Counter()
    seen, at_picture = collections.defaultdict(list), moving(rows)
    for at, topic, body in rows:
        if topic == gl.FACES:
            for face in body.get("faces") or []:
                seen[face["id"]].append((at, at - (body.get("age_ms") or 0), face))
    for looks in seen.values():
        for (was_at, _, _), (at, taken, _) in zip(looks, looks[1:]):
            if at - was_at <= gl.GONE and at_picture(taken) is not None:
                chance["all"] += 1
                chance["moving"] += at_picture(taken)
    for one in gl.glances(rows):
        if one["begins"] != "the head came":
            continue
        looks = seen[one["id"]]
        n = next(n for n, look in enumerate(looks) if look[0] == one["from"])
        before, (at, taken, now) = looks[n - 1][2], looks[n]
        row = out[why(before, now)]
        moved, was = at_picture(taken), turn(before)
        after = [turn(face) for then, _, face in looks[n + 1:] if then - at <= 1_000]
        jumped = was is not None and turn(now) is not None and abs(turn(now) - was) >= gl.STILL and any(one is not None and abs(one - was) < gl.STILL for one in after)
        row["n"] += 1
        row["known"] += moved is not None
        row["moving"] += bool(moved)
        row["jumped"] += jumped
        row["jumped as it moved"] += jumped and bool(moved)
    return out, chance


def verdict(out, chance):
    total = collections.Counter()
    for row in out.values():
        total.update(row)
    if total["n"] < LEAST:
        return ["too few to say"]
    says = []
    if out[WHY[0]]["n"] * 3 >= total["n"]:
        says.append("the place: the mend is in the allowance")
    more = total["known"] and chance["all"] and total["moving"] / total["known"] >= 1.5 * chance["moving"] / chance["all"]
    if total["jumped as it moved"] * 3 >= total["n"] and more:
        says.append("a picture taken in motion says nothing new of a head")
    if out[WHY[4]]["n"] * 3 >= total["n"]:
        says.append("not measured before: the first word on a head is where to look")
    return says or ["none of the three"]


def show(out, chance, hours):
    print("| the head came, by | times | an hour | the lamp was moving, of those known | the turn jumped and was back within a second | both |\n|---|---:|---:|---:|---:|---:|")
    for name in WHY:
        row = out[name]
        print(f"| {name} | {row['n']} | {row['n'] / hours:.0f} | {row['moving']} of {row['known']} | {row['jumped']} | {row['jumped as it moved']} |")
    print(f"\n- by chance: the lamp was moving in {chance['moving']} of {chance['all']} looks at a face\n- **{'; '.join(verdict(out, chance))}**")


def test():
    def face(yaw, x, facing, wide=0.1):
        return {"id": "a", "xmin": x - wide / 2, "xmax": x + wide / 2, "ymin": 0.3, "ymax": 0.5, **({} if yaw is None else {"yaw": yaw / 57.29578, "facing": facing})}

    def rows(looks, every=250, age=0, joints=()):
        return sorted([(10_000 + n * every, gl.FACES, {"faces": [one] if one else [], "age_ms": age}) for n, one in enumerate(looks)] + [(at, ot.JOINTS, {"velocity": [0.0, speed]}) for at, speed in joints], key=lambda one: one[0])
    assert (allowed(face(0, 0.5, True)), allowed(face(0, 0.75, True)), allowed(face(0, 1.0, True))) == (60, 84, 90)
    assert abs(FAST - 0.03835) < 1e-4
    kinds = [((70, 0.5), (70, 0.75), 0), ((70, 0.5), (40, 0.5), 1), ((70, 0.5), (50, 0.75), 2), ((88, 0.5), (75, 0.75), 3), ((None, 0.5), (40, 0.5), 4)]
    for (was, x), (now, to), which in kinds:
        out, chance = count(rows([face(was, x, False), face(now, to, True)]))
        assert {name: row["n"] for name, row in out.items()} == {WHY[which]: 1} and chance["all"] == 0, (which, out)
    # The picture's own time counts, and a reading too far from it says nothing.
    turned = [face(70, 0.5, False), face(40, 0.5, True), face(71, 0.5, False)]
    out, chance = count(rows(turned, age=150, joints=[(9_850, 0.0), (10_100, 1.0), (10_250, 0.0), (10_350, 0.0)]))
    assert dict(out[WHY[1]]) == {"n": 1, "known": 1, "moving": 1, "jumped": 1, "jumped as it moved": 1} and chance == {"all": 2, "moving": 1}, (out, chance)
    out, _ = count(rows(turned, joints=[(9_000, 1.0)]))
    assert out[WHY[1]]["known"] == 0 and out[WHY[1]]["jumped"] == 1 and out[WHY[1]]["jumped as it moved"] == 0
    # A real turn stays, one that is back after more than a second is no jump, and slower than the bar isn't moving.
    for looks, every in (([face(70, 0.5, False)] + [face(40, 0.5, True)] * 5, 250), (turned, 1_100)):
        out, _ = count(rows(looks, every, joints=[(10_000 + every, 0.03)]))
        assert (out[WHY[1]]["jumped"], out[WHY[1]]["known"], out[WHY[1]]["moving"]) == (0, 1, 0), out
    # A step of two degrees over the line and back is no jump. A joint may turn either way.
    out, _ = count(rows([face(61, 0.5, False), face(59, 0.5, True), face(61, 0.5, False)], joints=[(10_250, -1.0)]))
    assert (out[WHY[1]]["jumped"], out[WHY[1]]["moving"]) == (0, 1), out
    # Gone for longer than two seconds: a new face, none of these. The eyes' word is none either.
    assert not count(rows([face(70, 0.5, False), None, None, face(40, 0.5, True)], 1_000))[0]
    assert count(rows([face(70, 0.5, False), None, None, face(40, 0.5, True)], 1_000, joints=[(13_000, 1.0)]))[1]["all"] == 0
    assert not count(rows([{**face(70, 0.5, False), "looking": False}, face(40, 0.5, True)]))[0]
    # The bars.
    row = lambda n, **more: collections.Counter(n=n, **{name.replace("_", " "): one for name, one in more.items()})  # noqa: E731
    table = lambda **by: collections.defaultdict(collections.Counter, {WHY[int(at[1])]: one for at, one in by.items()})  # noqa: E731
    half = {"all": 100, "moving": 40}
    assert verdict(table(w0=row(33), w1=row(66)), half) == ["too few to say"]
    assert verdict(table(w0=row(34), w1=row(66)), half)[0].startswith("the place") and verdict(table(w0=row(33), w1=row(67)), half) == ["none of the three"]
    assert verdict(table(w1=row(100, known=100, moving=60, jumped_as_it_moved=34)), half)[0].startswith("a picture")
    assert verdict(table(w1=row(100, known=100, moving=59, jumped_as_it_moved=34)), half) == ["none of the three"]
    assert verdict(table(w1=row(100, known=100, moving=60, jumped_as_it_moved=33)), half) == ["none of the three"]
    assert verdict(table(w4=row(34), w1=row(66)), half)[0].startswith("not measured") and verdict(table(w4=row(33), w1=row(67)), half) == ["none of the three"]
    show(*count(rows(turned * 40, joints=[(10_000 + 250 * n, float(n % 3 == 1)) for n in range(120)])), 0.01)
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(f"{args.day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    rows = ot.need(sorted((one for name in args.files for one in ot.messages(name, (gl.FACES, ot.JOINTS)) if since <= one[0] <= until), key=lambda one: one[0]), gl.FACES, ot.JOINTS)
    show(*count(rows), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
