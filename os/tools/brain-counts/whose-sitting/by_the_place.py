#!/usr/bin/env python3
"""A visit begins though nobody has left: by which condition of the world's own, and would the seat have told whose it is? From a day's record. No model, no name, no word.

    by_the_place.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with humans/faces/tracked, world/state, body/joint_states
    by_the_place.py --test

`why_a_visit.py` asked who had gone in the last minute. That isn't what the world asks (`lost` in `pai-world`'s `view.rs`): a new face goes on with the stay of whoever was lost last, unless
- *two new in one look* · *two lost in one look* · *nobody lost* · *lost longer ago than a minute*
- or it was *taken for the lost one, and told apart* by a print or a name later. (Whether somebody is at the lamp at all, and a stay that was over, isn't read here: it stands under *taken*, as that.)
A visit is named by the face it began with, so each is held against the very look it began in.

**The place.** Nobody changes seats within a second, and the lamp knows how its head stood. A lost face and a new one are at one place when the middle of each lies within the width of the other, the head having turned less than
`STILL` degrees between, and neither has another at its place. That says somebody only where it's one to one.
- *Is it right?* Held against those that the world put right by itself later, by a print or a name: is the one at that place the one it turned out to be?

**First run, 10:45 to 12:00: missed,** it said somebody in 4 of 46. Half of all began as two were new in one look, as if the eyes had lost everybody at once: then the question is whether the lamp's *own head* had turned.
- *Its head had turned*: `STILL` degrees and more anywhere between the look they were lost in and the one they came in, there and back too. *Not known* (Learn on #13122) where the joints weren't read within `FRESH` ms
  before either look, or for longer than that between them and no turn was seen, or nobody had been lost: it stands apart, and where it could change the verdict there is none
- *The place in the room*: the same rule, with both boxes put where they lie in the room, across, by how the base stood for each (half the picture is `HALF` degrees; to the right in it is more). Up and down it doesn't ask: the arm moves too
Bars for that, set before it ran, and for hours that hadn't been looked at: the head had turned in **half** of those that stand · the place in the room right in **19 of 20**, of at least twenty, and says somebody in **half of those that stand**.

Bars, set before the first run: the place is right in **19 of 20**, of at least twenty · and it says somebody in **half of those that stand**. Both held: the place is worth building, as a guess that a print or a name undoes, like the
world's other guesses. Else it isn't built.
"""
import argparse, bisect, collections, datetime, pathlib, sys  # noqa: E401

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import why_a_visit as wv  # noqa: E402

FACES, STILL, KEPT, FRESH = "humans/faces/tracked", 3, 16, 300        # degrees; the world's own; ms, three of the joints' own beats
WHY = ("two new in one look", "two lost in one look", "nobody lost", "lost longer ago than a minute", "taken for the lost one, and told apart", "not in the looks")


def in_the_room(box, base):
    """Its left and right edge in degrees of the room."""
    return tuple(base + (2 * edge - 1) * ot.HALF for edge in box[:2])


def one_to_one(new, gone, together):
    """Of each new one who is where it is, where that is one and only them."""
    pairs = [(one, face) for one in new for face in gone if together(one, face)]
    return {one: face for one, face in pairs if sum(other == one for other, _ in pairs) == 1 and sum(other == face for _, other in pairs) == 1}


def at_one_place(one, other):
    """Both (left, right, top, bottom) of the picture."""
    middle = lambda box, n: (box[n] + box[n + 1]) / 2  # noqa: E731
    return all(a[n] <= middle(b, n) <= a[n + 1] for a, b in ((one, other), (other, one)) for n in range(0, len(one), 2))


def count(rows):
    kept, track_of, visit_of = collections.OrderedDict(), {}, {}      # by the face's passing id: its box, when, how the head stood
    joints = [(at, turn) for at, topic, body in rows if topic == ot.JOINTS and (turn := ot.base_of(body)) is not None]
    began, worlds, ages = {}, [], []

    def stood(at):
        n = bisect.bisect_right(joints, (at, float("inf"))) - 1
        return joints[n] if n >= 0 else (float("-inf"), None)

    def had_turned(since, until):
        if any(at - stood(at)[0] > FRESH for at in (since, until)):
            return None
        first = bisect.bisect_left(joints, stood(since))
        between = joints[first:bisect.bisect_right(joints, (until, float("inf")))]
        turns = [turn for _, turn in between]
        if max(turns) - min(turns) >= STILL:
            return True
        # It may have gone there and back where nobody read it.
        return None if any(after - before > FRESH for (before, _), (after, _) in zip(between, between[1:])) else False
    for at, topic, body in rows:
        if topic == wv.WORLD:
            worlds.append((at, body))
            for one in body.get("people") or []:
                for face in one.get("ids") or [one.get("track")]:
                    track_of[face] = one.get("track")
                    visit_of[face] = (one.get("visit") or {}).get("id")
        elif topic == FACES:
            faces = {one["id"].strip().lower(): one for one in body.get("faces") or [] if one.get("id")}
            follows = {face: (one.get("follows") or "").strip().lower() for face, one in faces.items()}
            box = {face: (one["xmin"], one["xmax"], one["ymin"], one["ymax"]) for face, one in faces.items()}
            new = [face for face in faces if face not in kept and follows[face] not in kept]
            read, turn = stood(at)
            base = turn if at - read <= FRESH else None
            if new:
                ages.append(at - read)
                there = {track_of.get(face, face) for face in faces if face in kept} | {track_of.get(follows[face], follows[face]) for face in faces if follows[face] in kept}
                gone = [(face, had) for face, had in kept.items() if track_of.get(face, face) not in there]
                last = max((had[1] for _, had in gone), default=None)
                lost = {track_of.get(face, face) for face, had in gone if had[1] == last}
                why = WHY[0] if len(new) > 1 else WHY[2] if not gone else WHY[1] if len(lost) > 1 else WHY[3] if at - last > wv.STAY else WHY[4]
                lately = {}
                for face, had in gone:          # the last box of each that is told as one
                    if at - had[1] <= wv.STAY:
                        lately[track_of.get(face, face)] = face, had
                gone = dict(lately.values())
                turned = {face: had_turned(had[1], at) for face, had in gone.items()}
                here = one_to_one(new, gone, lambda one, face: turned[face] is False and at_one_place(box[one], gone[face][0]))
                room = {} if base is None else one_to_one(new, [face for face, had in gone.items() if had[2] is not None], lambda one, face: at_one_place(in_the_room(box[one], base), in_the_room(gone[face][0], gone[face][2])))
                by_time = max(gone, key=lambda face: gone[face][1], default=None)
                for one in new:
                    began[one] = why, visit_of.get(here.get(one)), visit_of.get(room.get(one)), turned.get(by_time)
            for face in faces:
                kept.pop(face, None)
                kept[face] = box[face], at, base
            for face in [face for face in kept if face not in faces][:max(len(kept) - KEPT, 0)]:
                del kept[face]
    visits, right_for = wv.count(worlds), {}
    # Which visit each that was put right went over to: the one its number has afterwards.
    now = {}
    for _, body in worlds:
        people = {(one.get("face") or {}).get("n"): (one.get("visit") or {}).get("id") for one in body.get("people") or []}
        for n, visit in people.items():
            was = now.get(n)
            if was in visits and visit in visits and was != visit and visits[visit]["first"] < visits[was]["first"]:
                right_for.setdefault(was, visit)
        now = people
    out = []
    for visit, had in visits.items():
        why, place, room, turned = began.get(visit.split("-", 2)[-1].lower(), (WHY[5], None, None, None))
        out.append({"why": why, "fate": wv.fate(had), "place": place, "room": room, "turned": turned, "right": right_for.get(visit)})
    return out, sorted(ages)


def show(out, ages):
    print("| a visit began, by the world's own condition | times | put right | a glance | **stands** | · its head had turned | · not known | · the place says who | · the place in the room does |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for why in WHY:
        its = [one for one in out if one["why"] == why]
        if its:
            fates = collections.Counter(one["fate"] for one in its)
            print(f"| {why} | {len(its)} | {fates['put right']} | {fates['a glance']} | {fates['stands']} | {sum(one['fate'] == 'stands' and one['turned'] is True for one in its)} | {sum(one['fate'] == 'stands' and one['turned'] is None for one in its)} | " + " | ".join(str(sum(one["fate"] == "stands" and bool(one[what]) for one in its)) for what in ("place", "room")) + " |")
    stands = [one for one in out if one["fate"] == "stands"]
    few = len(stands) < 10
    turned, unknown = sum(one["turned"] is True for one in stands), sum(one["turned"] is None for one in stands)
    verdict = "too few to say" if few else "held" if turned * 2 >= len(stands) else "**missed**" if (turned + unknown) * 2 < len(stands) else "**can't be told:** it hangs on those not known"
    print(f"\n- its own head had turned in {turned} of {len(stands)} that stand, not known in {unknown} · bar half: {verdict}")
    print(f"- in {sum(one['turned'] is True for one in out)} of all {len(out)}, not known in {sum(one['turned'] is None for one in out)}")
    if ages:
        print(f"- the joints were last read {ages[len(ages) // 2]:.0f} ms before a new face's look, nine in ten within {ages[len(ages) * 9 // 10]:.0f} ms")
    for what, name in (("place", "the place in the picture"), ("room", "the place in the room")):
        known = [one for one in out if one["right"] and one[what]]
        good, says = sum(one[what] == one["right"] for one in known), sum(bool(one[what]) for one in stands)
        print(f"- {name}, held against those put right later: right in {good} of {len(known)} · bar 19 in 20: " + ("too few to say" if len(known) < 20 else "held" if good * 20 >= 19 * len(known) else "**missed**"))
        print(f"- it says somebody in {says} of {len(stands)} that stand · bar half: " + ("too few to say" if few else "held" if says * 2 >= len(stands) else "**missed**"))


def test():
    s, rows = 1000, []

    def look(at, *faces):
        rows.append((at, FACES, {"faces": [{"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.2, "ymax": 0.4} for face, x in faces]}))

    def world(at, *people):
        rows.append((at + 1, wv.WORLD, {"people": [{"track": track, "ids": list(ids), "face": {"n": n}, "visit": {"id": visit}} for n, track, visit, *ids in people]}))
    rows.extend((at * 100 - 5, ot.JOINTS, {"name": ["base_yaw"], "position": [0.0 if at < 215 else 0.5]}) for at in range(0, 221))
    a, b = (1, "f1", "visit-1-f1", "f1"), (2, "f2", "visit-1-f2", "f2")
    for at in range(0, 10):
        look(at * s, ("f1", 0.2), ("f2", 0.8))
        world(at * s, a, b)
    look(10 * s)
    world(10 * s)
    # Both were lost in one look, and both come back at their places in one.
    for at in range(11, 13):
        look(at * s, ("f3", 0.21), ("f4", 0.79))
        world(at * s, (3, "f3", "visit-11-f3", "f3"), (4, "f4", "visit-11-f4", "f4"))
    for at in range(13, 20):
        look(at * s, ("f3", 0.21), ("f4", 0.79))
        world(at * s, (3, "f1", "visit-1-f1", "f1", "f3"), (4, "f4", "visit-11-f4", "f4"))      # the one is put right, the other stands
    look(20 * s, ("f3", 0.21))
    world(20 * s, (3, "f1", "visit-1-f1", "f1", "f3"))
    look(21 * s, ("f3", 0.21))
    look(22 * s, ("f3", 0.21), ("f5", 0.5))        # one lost, one new, and elsewhere
    for at in range(22, 30):
        world(at * s, (3, "f1", "visit-1-f1", "f1", "f3"), (5, "f5", "visit-22-f5", "f5"))
    rows.sort(key=lambda row: row[0])
    every, ages = count(rows)
    out = dict(enumerate(every))
    said = [(one["why"], one["fate"], one["place"], one["right"]) for one in out.values()]
    assert said == [(WHY[0], "stands", None, None), (WHY[0], "stands", None, None), (WHY[0], "put right", "visit-1-f1", "visit-1-f1"), (WHY[0], "stands", "visit-1-f2", None), (WHY[4], "stands", None, None)], said
    # The head turns by a quarter of the picture as both are lost: each is elsewhere in it, and where they were in the room.
    import math  # noqa: PLC0415
    first = list(rows)
    rows.clear()
    for at, turn, one, two, ids in ((0, 0, 0.4, 0.7, ("g1", "g2")), (4, 0, 0.4, 0.7, ("g1", "g2")), (5, 0.25, 0.15, 0.45, ("g3", "g4")), (9, 0.25, 0.15, 0.45, ("g3", "g4"))):
        rows.append((at * s - 5, ot.JOINTS, {"name": ["base_yaw"], "position": [math.radians(turn * 2 * ot.HALF)]}))
        look(at * s, (ids[0], one), (ids[1], two))
        world(at * s, *((n, face, f"visit-{face}-{face}", face) for n, face in enumerate(ids, 1 if at < 5 else 3)))
    went = [(one["why"], one["turned"], one["place"], one["room"]) for one in count(rows)[0]]
    assert went[2:] == [(WHY[0], True, None, "visit-g1-g1"), (WHY[0], True, None, "visit-g2-g2")], went
    assert at_one_place((0, 1, 0, 1), (0.2, 1.2, 0, 1)) and not at_one_place((0, 1, 0, 1), (0.6, 1.6, 0, 1))
    show(every, ages)
    turns = [one["turned"] for one in every]
    assert turns[2:] == [False, False, True], turns
    # The same without the joints: nothing is known, and nothing said.
    assert {one["turned"] for one in count([row for row in rows if row[1] != ot.JOINTS])[0]} == {None}
    # There and back between two looks is a turn too.
    back = [row for row in first if row[1] != ot.JOINTS] + [(at * 100 - 5, ot.JOINTS, {"name": ["base_yaw"], "position": [0.5 if at == 105 else 0.0]}) for at in range(0, 221)]
    # A hole in the readings between the looks hides one: then it isn't known.
    hole = [row for row in back if row[1] != ot.JOINTS or not 10_200 <= row[0] <= 10_800]
    assert [one["turned"] for one in count(sorted(hole, key=lambda row: row[0]))[0]][2:4] == [None, None]
    assert [one["turned"] for one in count(sorted(back, key=lambda row: row[0]))[0]][2:4] == [True, True]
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
    rows = sorted((one for name in args.files for one in ot.messages(name, (wv.WORLD, FACES)) if ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    print(f"{dict(collections.Counter(topic for _, topic, _ in rows))}\n")
    show(*count(rows))


if __name__ == "__main__":
    main()
