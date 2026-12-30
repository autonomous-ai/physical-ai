#!/usr/bin/env python3
"""A near face is lost and somebody comes under a new number: do the eyes say that it was here before? From a day's looks and joints. Counts only: no model, no name, no number of a face, no picture.

    back_as_new.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with humans/faces/tracked and body/joint_states
    back_as_new.py --test

Which faces: every near face `lost_in_a_turn.py` doesn't find under its own number 3 s later, in a turn and standing still. What came of each within `SOON` s of when it was last seen:
- *its own number again*: nothing was lost
- *told as here before*: a new face came, and the eyes say of it that it is this one (`again`). They name the last number they had told of that person, so both are followed back to the first
- *it follows it, by the place*: only `follows` says so
- *a new face, and nothing told*: a near one came, and the eyes said neither who it was nor who it isn't. **It may be somebody else**; nobody can tell from here
- *a new face, told to be somebody else*: another one who was here, or not this one (`unlike`)
- *nobody new*: they went, or didn't look again
A new face is one whose number was first seen in those `SOON` s and that was near in them. **Only what was seen and told in them counts,** so how long the record ran on changes nothing. Each new face stands for one lost face at most: those told first, then by the place, then those of whom nothing was told, and what is left over is somebody else. Where no look was told for `SHUT` s in between, the camera was shut and the eyes had forgotten everybody: not counted. The eyes begin their numbers anew when they start: `apart` keeps those apart.

**Bar, set before the run (30 Dec), for each stretch by itself, in a turn, over at least 20 back under a new number (told, and nothing told):**
- **told in 2 of 3 or more**: nothing is to be built, the eyes know who it is
- **told in 1 of 3 or fewer**: then why, by `why_silent.py`; nothing is built by this count
- between the two, or the two stretches say different things: nothing yet
Strangers are among those of whom nothing was told, so the share told is rather too low than too high: few is only a reason to look. Whether the eyes were right in what they told, this can't see.
Beside it, of those of whom nothing was told: how many were told as here before only after their `SOON` s (a face that came at their end had no time to be), how many were near for less than `BRIEF` s, too short to be read twice, and how many came within `QUICK` s. Strangers come as often late as soon.
"""
import argparse, collections, datetime, pathlib, statistics, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lost_in_a_turn as lt  # noqa: E402

ot = lt.ot
SOON, QUICK, BRIEF, SHUT, AWAY, LEAST = 60_000, 10_000, 2_000, 5_000, 10_000, 20
OWN, TOLD, PLACE, SILENT, OTHER, NOBODY = KINDS = ("its own number again", "told as here before", "it follows it, by the place", "a new face, and nothing told", "a new face, told to be somebody else", "nobody new")
NOT = ("the camera was shut in between", "too near the end")
HOW = ("in a turn", "still")


def apart(rows):
    """The same rows, each number with which start of the eyes it is from. They give numbers in order: one that was gone for long, or lies far under the newest, is from a new start."""
    start, newest, last, out = 0, 0, {}, []
    for at, topic, body in rows:
        if topic == lt.FACES:
            here = [int(one["id"][1:]) for one in body.get("faces") or [] if one.get("id")]
            if any(at - last[n] > AWAY if n in last else n < newest - 20 for n in here):
                start, newest, last = start + 1, 0, {}
            for n in here:
                last[n], newest = at, max(newest, n)
            name = lambda face, start=start: face and f"{start}{face}"  # noqa: E731
            body = {"faces": [{**one, "id": name(one.get("id")), "follows": name(one.get("follows"))} for one in body.get("faces") or []],
                    "again": {name(new): name(was) for new, was in (body.get("again") or {}).items()}, "unlike": {name(new): [name(was) for was in others] for new, others in (body.get("unlike") or {}).items()}}
        out.append((at, topic, body))
    return out


class Day:
    def __init__(self, rows):
        self.seen, self.near, self.times = collections.defaultdict(list), collections.defaultdict(list), []
        # Each only as it changes: when, of whom, what.
        self.was, self.follows, self.unlike, newest = [], [], [], {}

        def note(changes, at, new, what):
            if newest.get((id(changes), new)) != what:
                newest[id(changes), new] = what
                changes.append((at, new, what))
        for at, topic, body in rows:
            if topic != lt.FACES:
                continue
            self.times.append(at)
            for one in body["faces"]:
                if not one["id"]:
                    continue
                self.seen[one["id"]].append(at)
                if one["ymax"] - one["ymin"] >= lt.NEAR:
                    self.near[one["id"]].append(at)
                # Both are said at every look, and end where the old face is there again: then the two aren't one. (What was seen in a face also ends where somebody asks to be forgotten.)
                note(self.follows, at, one["id"], one["follows"])
                note(self.was, at, one["id"], body["again"].get(one["id"]))
            for new, others in body["unlike"].items():
                note(self.unlike, at, new, frozenset(others))
        self.shut = [(one, other) for one, other in zip(self.times, self.times[1:]) if other - one > SHUT]


class Known:
    """What the eyes had told by then, and nothing they told later."""

    def __init__(self, day, until):
        self.was, self.follows = ({new: what for new, what in {new: what for at, new, what in changes if at <= until}.items() if what} for changes in (day.was, day.follows))
        self.links, self.unlike = collections.defaultdict(list), collections.defaultdict(set)
        for at, new, was in day.was:
            if at <= until:
                self.links[new].append((at, was))
        for at, new, others in day.unlike:
            if at <= until:
                self.unlike[new] |= others

    def chain(self, face, by):
        """Whoever this face was before, itself first."""
        chain = [face]
        while (face := by.get(face)) and face not in chain:
            chain.append(face)
        return chain

    def is_told(self, new, old):
        return new in self.was and self.chain(new, self.was)[-1] == self.chain(old, self.was)[-1]

    def told_since(self, new, old):
        """Since when it is told as this one, and not as somebody else or as nobody before."""
        since, who = None, self.chain(old, self.was)[-1]
        for at, was in self.links[new]:
            since = (since or at) if was and self.chain(was, self.was)[-1] == who else None
        return since

    def by_place(self, new, old):
        """What the eyes saw in the face wins over its place."""
        return new not in self.was and old in self.chain(new, self.follows)[1:] and not self.is_not(new, old)

    def is_not(self, new, old):
        return bool(self.unlike[new] & set(self.chain(old, self.was)))

    def is_silent(self, new, old):
        """Whoever is told of as another one, or as not this one, is nobody of whom nothing was told."""
        return new not in self.was and new not in self.follows and not self.is_not(new, old)


def pairs(lost, new_for):
    """Each lost face with one new face of its own, for as many of them as can have one: the first lost first, each with whoever came soonest of those still free. Only where none is free does another lost face change to a later one."""
    of = {}

    def finds(one, asked):
        free = next((new for new in new_for(one) if new not in of), None)
        if free is not None:
            of[free] = one
            return True
        for new in new_for(one):
            if new not in asked:
                asked.add(new)
                if finds(of[new], asked):
                    of[new] = one
                    return True
        return False

    for one in range(len(lost)):
        finds(one, set())
    return {one: new for new, one in of.items()}


def count(rows):
    rows, lost, did = apart(rows), [], collections.Counter()
    lt.count(rows, lost)
    day, taken, open_, waits = Day(rows), set(), [], collections.defaultdict(list)
    came = sorted((day.seen[face][0], near[0], face) for face, near in day.near.items())
    ever = Known(day, day.times[-1])
    for _, how, face, seen, _, _ in sorted(lost, key=lambda one: one[3]):
        until = seen + SOON
        if until + BRIEF > day.times[-1]:
            did[NOT[1], how] += 1
        elif any(seen <= one and one < until for one, _ in day.shut):
            did[NOT[0], how] += 1
        elif any(seen < at <= until for at in day.seen[face]):
            did[OWN, how] += 1
        else:
            open_.append((how, face, seen, [new for at, near, new in came if seen < at and near <= until], Known(day, until)))
    for kind, fits in ((TOLD, Known.is_told), (PLACE, Known.by_place), (SILENT, Known.is_silent), (OTHER, lambda known, new, old: True)):
        found = pairs(open_, lambda one: [new for new in open_[one][3] if new not in taken and fits(open_[one][4], new, open_[one][1])])
        for how, face, seen, _, known, new in ((*open_[one], new) for one, new in found.items()):
            did[kind, how] += 1
            if kind == TOLD:
                waits[how].append(known.told_since(new, face) - day.seen[new][0])
            if kind == SILENT:
                near = [at for at in day.near[new] if at <= seen + SOON + BRIEF]
                did["near for less", how] += near[-1] - near[0] < BRIEF
                did["soon", how] += day.seen[new][0] - seen <= QUICK
                did["told later", how] += ever.is_told(new, face)
        taken |= set(found.values())
        open_ = [one for at, one in enumerate(open_) if at not in found]
    for how, *_ in open_:
        did[NOBODY, how] += 1
    return did, waits


def verdict(did, how="in a turn"):
    told, back = did[TOLD, how], did[TOLD, how] + did[SILENT, how]
    if back < LEAST:
        return "too few to say"
    return "**told**: nothing is to be built" if told * 3 >= back * 2 else "**not told**: look why" if told * 3 <= back else "between the two: nothing yet"


def show(did, waits):
    print(f"| a near face lost, and what came within {SOON // 1000} s | in a turn | still |\n|---|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | " + " | ".join(str(did[kind, how]) for how in HOW) + " |")
    print("".join(f"| *{kind}, not counted* | " + " | ".join(str(did[kind, how]) for how in HOW) + " |\n" for kind in NOT))
    for how in HOW:
        back = did[TOLD, how] + did[SILENT, how]
        after = f", told {statistics.median(waits[how]) / 1000:.1f} s after the face came, the middle" if waits[how] else ""
        print(f"- {how}, back under a new number: {back}, told as here before {did[TOLD, how]}, {100 * did[TOLD, how] / back if back else 0:.0f} of 100{after}")
        print(f"- · of the {did[SILENT, how]} of whom nothing was told: told as here before only later {did['told later', how]}, near for less than {BRIEF // 1000} s {did['near for less', how]}, came within {QUICK // 1000} s {did['soon', how]}")
    print(f"- in a turn, by this stretch: {verdict(did)}")


def test():
    s = 1000

    def day(*faces, again=None, unlike=None, base=lambda at: 0.0, shut=(0, 0), ends=80):
        """`faces`: number, where across, from when to when in s, whom it follows. `again` and `unlike`: number, from when, what is told."""
        rows = [(at, ot.JOINTS, {"name": ["base_yaw", "head_pitch", "shoulder", "elbow"], "position": [lt.math.radians(base(at)), 0.0, 0.0, 0.0]}) for at in range(0, ends * s, 100)]
        for at in range(5, ends * s, 250):
            if shut[0] * s <= at < shut[1] * s:
                continue
            there = [{"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.3, "ymax": 0.3 + (high or [0.3])[0], "follows": follows} for face, x, since, until, follows, *high in faces if since * s <= at < until * s]
            ids = {one["id"] for one in there}
            told = lambda what: {new: it for new, since, it in what or [] if at >= since * s and new in ids}  # noqa: E731
            rows.append((at, lt.FACES, {"faces": there, "again": told(again), "unlike": told(unlike)}))
        return sorted(rows, key=lambda row: row[0])

    def only(rows, *kinds, how="still"):
        did, waits = count(rows)
        got = {key: n for key, n in did.items() if key[0] in (*KINDS, *NOT) and n}
        assert got == dict(collections.Counter((kind, how) for kind in kinds)), (got, kinds)
        return did, waits
    old = ("f1", 0.5, 0, 1, None)
    new = ("f2", 0.5, 9, 80, None)
    only(day(old), NOBODY)
    only(day(old, ("f1", 0.5, 8, 80, None)), OWN)
    did, waits = only(day(old, new, again=[("f2", 11, "f1")]), TOLD)
    assert [round(one / s) for one in waits["still"]] == [2], waits
    did, _ = only(day(old, new), SILENT)
    assert (did["near for less", "still"], did["soon", "still"]) == (0, 1), did
    did, _ = only(day(old, ("f2", 0.5, 30, 31, None)), SILENT, NOT[1])      # f2 is lost too, near the end
    assert (did["near for less", "still"], did["soon", "still"]) == (1, 0), did
    only(day(old, ("f2", 0.5, 62, 80, None)), NOBODY)
    only(day(old, ("f2", 0.5, 9, 80, None, 0.1)), NOBODY)
    only(day(old, new, unlike=[("f2", 12, ["f1"])]), OTHER)
    only(day(old, ("f2", 0.5, 1.5, 80, "f1")))       # kept, by the place
    only(day(old, ("f2", 0.5, 4, 80, "f1")), PLACE)
    # They are told by the last number told of them: the lost one was told as f1 itself, or both are.
    three = [("f1", 0.2, 0, 0.2, None), ("f2", 0.5, 0.2, 5, None), ("f3", 0.5, 12, 80, None)]
    for was in ("f1", "f2"):
        did, _ = count(day(*three, again=[("f2", 1, "f1"), ("f3", 13, was)]))
        assert did[TOLD, "still"] == 2 and not did[SILENT, "still"], (was, did)       # lost twice, told twice
    # Told as one who was here, and not the lost one.
    did, _ = count(day(("f1", 0.2, 0, 70, None), ("f2", 0.6, 0, 1, None), ("f3", 0.6, 12, 80, None), again=[("f3", 13, "f0")]))
    assert did[OTHER, "still"] == 1 and not did[SILENT, "still"] and not did[TOLD, "still"], did
    # One new face for two lost ones stands for one; and who is told isn't also the silent one of the other.
    two = [("f1", 0.3, 0, 1, None), ("f2", 0.7, 0, 1, None), ("f3", 0.5, 9, 80, None)]
    only(day(*two), SILENT, NOBODY)
    only(day(*two, again=[("f3", 10, "f2")]), TOLD, NOBODY)
    only(day(*two, ("f4", 0.8, 9, 80, None), again=[("f3", 10, "f1")]), TOLD, SILENT)
    only(day(*two, again=[("f2", 0, "f1"), ("f3", 10, "f1")]), TOLD, NOBODY)
    # Only what came in the 60 s: who was far in them is nobody new, and what is told later is told later, however long the record is.
    turn = lambda at: min(max(at - s, 0) / 100, 15.0)  # noqa: E731
    far_then_near = [("f2", 0.5, 9, 70, None, 0.09), ("f2", 0.5, 70, 100, None)]
    for ends in (64, 68, 100):
        for again in (None, [("f2", 72, "f1")]):
            only(day(("f1", 0.6, 0, 1, None), *far_then_near, again=again, base=turn, ends=ends), NOBODY, how="in a turn")
    for ends, later in ((64, 0), (100, 1)):
        did, _ = only(day(old, ("f2", 0.5, 9, 100, None), again=[("f2", 72, "f1")], ends=ends), SILENT)
        assert did["told later", "still"] == later, did
    only(day(old, ("f2", 0.5, 9, 100, None), unlike=[("f2", 72, ["f1"])], ends=100), SILENT)
    only(day(old, ("f2", 0.5, 9, 72, None), ("f2", 0.5, 72, 100, "f1"), ends=100), SILENT)
    for until, less in ((60.5, 1), (62.3, 0), (90, 0)):       # near at the very end of them: for how long is still seen
        did, _ = count(day(old, ("f2", 0.5, 59.5, until, None), ends=100))
        assert (did[SILENT, "still"], did["near for less", "still"]) == (1, less), (until, did)
    # What was told of the lost one's earlier number counts for them, and the last that was told of a new one.
    before = [("f1", 0.2, 0, 0.2, None), ("f2", 0.5, 0.2, 5, None), ("f3", 0.5, 12, 80, None)]
    did, _ = count(day(*before, again=[("f2", 1, "f1")], unlike=[("f3", 13, ["f1"])]))
    assert (did[TOLD, "still"], did[OTHER, "still"], did[SILENT, "still"]) == (1, 1, 0), did
    only(day(old, new, again=[("f2", 10, "f0"), ("f2", 12, "f1")]), TOLD)
    # Who follows somebody else is somebody else, and so is who follows this one and is told to be another.
    only(day(old, ("f2", 0.5, 9, 80, "f0")), OTHER)
    only(day(old, ("f2", 0.5, 4, 80, "f1"), again=[("f2", 5, "f0")]), OTHER)
    # Learn's: a link by the place that ends is none any more, and what was seen in the face wins over the place.
    follower = [("f2", 0.5, 4, 5, "f1"), ("f2", 0.5, 5, 80, None)]
    for how, base in (("in a turn", turn), ("still", lambda at: 0.0)):
        only(day(("f1", 0.6, 0, 1, None), *follower, base=base), SILENT, how=how)
        only(day(("f1", 0.6, 0, 1, None), *follower, unlike=[("f2", 5, ["f1"])], base=base), OTHER, how=how)
    only(day(old, ("f2", 0.5, 4, 80, "f1"), unlike=[("f2", 5, ["f1"])]), OTHER)
    # Told as this one for a moment only, and then as nobody who was here.
    taken_back = [(at, topic, {**body, "again": body["again"] if at < 20 * s else {}} if topic == lt.FACES else body) for at, topic, body in day(old, new, again=[("f2", 10, "f1")])]
    only(taken_back, SILENT)
    # How long until they were told as this one, not as whoever they were taken for first.
    for tells, wait in (([(10, "f0"), (19, "f1")], 10), ([(10, "f1")], 1), ([(10, "f1"), (12, "f0"), (19, "f1")], 10)):
        _, waits = only(day(old, new, again=[("f2", at, was) for at, was in tells]), TOLD)
        assert [round(one / s) for one in waits["still"]] == [wait], (tells, waits)
    # Told as the same person by another of their numbers meanwhile: told since the first.
    named = [("f1", 0.5, 0, 1, None), ("f2", 0.5, 2, 5, None), ("f3", 0.5, 12, 80, None)]
    _, waits = count(day(*named, again=[("f2", 2, "f1"), ("f3", 13, "f2"), ("f3", 20, "f1")]))
    assert sorted(round(one / s) for one in waits["still"]) == [0, 1], waits
    # Two lost, two came, either could be either: each with the one that came as they did.
    assert pairs([0, 1], lambda one: ["a", "b"]) == {0: "a", 1: "b"}
    assert pairs([0, 1], lambda one: [["a", "b"], ["a"]][one]) == {0: "b", 1: "a"}
    assert pairs([0, 1, 2], lambda one: [["a", "b"], ["a", "c"], ["a"]][one]) == {0: "b", 1: "c", 2: "a"}
    # One who came is told to be neither, or not the first: they stand for one of the two lost, and for the one they may be.
    only(day(*two, unlike=[("f3", 10, ["f1", "f2"])]), OTHER, NOBODY)
    for which in ("f1", "f2"):
        only(day(*two, unlike=[("f3", 10, [which])]), SILENT, NOBODY)
    # Two came, and the second isn't one of the lost: so the first is that one, whoever was lost first.
    for which in ("f1", "f2"):
        only(day(*two, ("f4", 0.8, 12, 80, None), unlike=[("f4", 13, [which])]), SILENT, SILENT)
    # The camera shut meanwhile, and a record that ends too soon.
    only(day(old, new, shut=(3, 9)), NOT[0])
    only(day(old, new, ends=50), NOT[1])
    only(day(old, new, ends=62), NOT[1])
    # In a turn.
    only(day(("f1", 0.6, 0, 1, None), new, base=turn), SILENT, how="in a turn")
    # The eyes begin anew: f1 is somebody else then, and nobody's own number again.
    again = apart(day(("f7", 0.5, 0, 1, None), ("f8", 0.5, 2, 5, None), ("f7", 0.5, 30, 80, None)))
    assert [sorted({one["id"] for at, topic, body in again if topic == lt.FACES and since <= at < until for one in body["faces"]}) for since, until in ((0, s), (2 * s, 5 * s), (30 * s, 80 * s))] == [["0f7"], ["0f8"], ["1f7"]]
    late = apart(day(("f6", 0.2, 0, 9, None), ("f5", 0.7, 1, 9, None)))
    assert {one["id"] for _, topic, body in late if topic == lt.FACES for one in body["faces"]} == {"0f5", "0f6"}, "told a look later than a newer one"
    # The bar.
    made = lambda told, silent: verdict(collections.Counter({(TOLD, "in a turn"): told, (SILENT, "in a turn"): silent}))  # noqa: E731
    assert [made(*one).split(":")[0] for one in ((20, 10), (19, 11), (11, 19), (10, 20), (19, 0), (0, 20))] == ["**told**", "between the two", "between the two", "**not told**", "too few to say", "**not told**"]
    show(did, waits)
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
    rows = (one for name in args.files for one in ot.messages(name, (lt.FACES,)) if one[1] in (lt.FACES, ot.JOINTS) and ends[0] <= one[0] <= ends[1])
    show(*count(sorted(rows, key=lambda one: one[0])))


if __name__ == "__main__":
    main()
