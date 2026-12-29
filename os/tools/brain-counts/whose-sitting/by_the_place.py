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

Bars, set before the run: the place is right in **19 of 20**, of at least twenty · and it says somebody in **half of those that stand**. Both held: the place is worth building, as a guess that a print or a name undoes, like the
world's other guesses. Else it isn't built.
"""
import argparse, collections, datetime, pathlib, sys  # noqa: E401

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent), str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to")]
import one_thing as ot  # noqa: E402
import why_a_visit as wv  # noqa: E402

FACES, STILL, KEPT = "humans/faces/tracked", 3, 16
WHY = ("two new in one look", "two lost in one look", "nobody lost", "lost longer ago than a minute", "taken for the lost one, and told apart", "not in the looks")


def at_one_place(one, other):
    """Both (left, right, top, bottom) of the picture."""
    middle = lambda box, n: (box[n] + box[n + 1]) / 2  # noqa: E731
    return all(a[n] <= middle(b, n) <= a[n + 1] for a, b in ((one, other), (other, one)) for n in (0, 2))


def count(rows):
    kept, track_of, visit_of = collections.OrderedDict(), {}, {}      # by the face's passing id: its box, when, how the head stood
    base, began = None, {}
    worlds = []
    for at, topic, body in rows:
        if topic == ot.JOINTS:
            turn = ot.base_of(body)
            base = base if turn is None else turn
        elif topic == wv.WORLD:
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
            if new:
                there = {track_of.get(face, face) for face in faces if face in kept} | {track_of.get(follows[face], follows[face]) for face in faces if follows[face] in kept}
                gone = [(face, had) for face, had in kept.items() if track_of.get(face, face) not in there]
                last = max((had[1] for _, had in gone), default=None)
                lost = {track_of.get(face, face) for face, had in gone if had[1] == last}
                why = WHY[0] if len(new) > 1 else WHY[2] if not gone else WHY[1] if len(lost) > 1 else WHY[3] if at - last > wv.STAY else WHY[4]
                lately = {}
                for face, had in gone:          # the last box of each that is told as one
                    if at - had[1] <= wv.STAY:
                        lately[track_of.get(face, face)] = face, had
                still = [(face, had) for face, had in lately.values() if base is None or had[2] is None or abs(base - had[2]) < STILL]
                pairs = [(one, face) for one in new for face, had in still if at_one_place(box[one], had[0])]
                for one in new:
                    mine = [face for other, face in pairs if other == one]
                    alone = len(mine) == 1 and sum(face == mine[0] for _, face in pairs) == 1
                    began[one] = why, visit_of.get(mine[0]) if alone else None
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
        why, place = began.get(visit.split("-", 2)[-1].lower(), (WHY[5], None))
        out.append({"why": why, "fate": wv.fate(had), "place": place, "right": right_for.get(visit)})
    return out


def show(out):
    print("| a visit began, by the world's own condition | times | put right | a glance | **stands** | · of these the place says who |\n|---|---:|---:|---:|---:|---:|")
    for why in WHY:
        its = [one for one in out if one["why"] == why]
        if its:
            fates = collections.Counter(one["fate"] for one in its)
            print(f"| {why} | {len(its)} | {fates['put right']} | {fates['a glance']} | {fates['stands']} | {sum(one['fate'] == 'stands' and bool(one['place']) for one in its)} |")
    known = [one for one in out if one["right"] and one["place"]]
    good, stands = sum(one["place"] == one["right"] for one in known), [one for one in out if one["fate"] == "stands"]
    says = sum(bool(one["place"]) for one in stands)
    print(f"\n- the place, held against those put right later: right in {good} of {len(known)} · bar 19 in 20: " + ("too few to say" if len(known) < 20 else "held" if good * 20 >= 19 * len(known) else "**missed**"))
    print(f"- it says somebody in {says} of {len(stands)} that stand · bar half: " + ("too few to say" if len(stands) < 10 else "held" if says * 2 >= len(stands) else "**missed**"))


def test():
    s, rows = 1000, []

    def look(at, *faces):
        rows.append((at, FACES, {"faces": [{"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.2, "ymax": 0.4} for face, x in faces]}))

    def world(at, *people):
        rows.append((at + 1, wv.WORLD, {"people": [{"track": track, "ids": list(ids), "face": {"n": n}, "visit": {"id": visit}} for n, track, visit, *ids in people]}))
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
    rows.append((20 * s + 5, ot.JOINTS, {"name": ["base_yaw"], "position": [0.0]}))
    look(21 * s, ("f3", 0.21))
    rows.append((21 * s + 5, ot.JOINTS, {"name": ["base_yaw"], "position": [0.5]}))
    look(22 * s, ("f3", 0.21), ("f5", 0.5))        # one lost, one new, and elsewhere
    for at in range(22, 30):
        world(at * s, (3, "f1", "visit-1-f1", "f1", "f3"), (5, "f5", "visit-22-f5", "f5"))
    out = {n: one for n, one in enumerate(count(rows))}
    said = [(one["why"], one["fate"], one["place"], one["right"]) for one in out.values()]
    assert said == [(WHY[0], "stands", None, None), (WHY[0], "stands", None, None), (WHY[0], "put right", "visit-1-f1", "visit-1-f1"), (WHY[0], "stands", "visit-1-f2", None), (WHY[4], "stands", None, None)], said
    assert at_one_place((0, 1, 0, 1), (0.2, 1.2, 0, 1)) and not at_one_place((0, 1, 0, 1), (0.6, 1.6, 0, 1))
    show(list(out.values()))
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
    show(count(rows))


if __name__ == "__main__":
    main()
