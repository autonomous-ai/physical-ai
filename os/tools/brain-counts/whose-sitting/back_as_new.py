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
Each new face stands for one lost face, those told first and then the soonest. Where no look was told for `SHUT` s in between, the camera was shut and the eyes had forgotten everybody: not counted. The eyes begin their numbers anew when they start: `apart` keeps those apart.

**Bar, set before the run (30 Dec), for each stretch by itself, in a turn, over at least 20 back under a new number (told, and nothing told):**
- **told in 2 of 3 or more**: nothing is to be built, the eyes know who it is
- **told in 1 of 3 or fewer**: then why, by `why_silent.py`; nothing is built by this count
- between the two, or the two stretches say different things: nothing yet
Strangers are among those of whom nothing was told, so the share told is rather too low than too high: few is only a reason to look. Whether the eyes were right in what they told, this can't see.
Beside it, of those of whom nothing was told: how many were near for less than `BRIEF` s, too short to be read twice, and how many came within `QUICK` s. Strangers come as often late as soon.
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
        self.seen, self.near, self.was, self.told, self.follows, self.unlike = collections.defaultdict(list), collections.defaultdict(list), {}, {}, {}, collections.defaultdict(set)
        self.times = []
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
                if one["follows"]:
                    self.follows[one["id"]] = one["follows"]
            for new, was in body["again"].items():
                self.was[new] = was
                self.told.setdefault(new, at)
            for new, others in body["unlike"].items():
                self.unlike[new].update(others)
        self.shut = [(one, other) for one, other in zip(self.times, self.times[1:]) if other - one > SHUT]

    def chain(self, face, by):
        """Whoever this face was before, itself first."""
        chain = [face]
        while (face := by.get(face)) and face not in chain:
            chain.append(face)
        return chain

    def is_told(self, new, old):
        return new in self.was and self.chain(new, self.was)[-1] == self.chain(old, self.was)[-1]


def count(rows):
    rows, lost, did = apart(rows), [], collections.Counter()
    lt.count(rows, lost)
    day, taken, open_, waits = Day(rows), set(), [], collections.defaultdict(list)
    came = sorted((at[0], face) for face, at in day.seen.items() if face in day.near)
    for _, how, face, seen, _, _ in sorted(lost, key=lambda one: one[3]):
        until = seen + SOON
        if until > day.times[-1]:
            did[NOT[1], how] += 1
        elif any(seen <= one and one < until for one, _ in day.shut):
            did[NOT[0], how] += 1
        elif any(seen < at <= until for at in day.seen[face]):
            did[OWN, how] += 1
        else:
            open_.append((how, face, seen, [new for at, new in came if seen < at <= until]))
    for kind, of in ((TOLD, day.is_told), (PLACE, lambda new, old: new not in day.was and old in day.chain(new, day.follows)[1:])):
        for one in list(open_):
            how, face, seen, new = one
            if (it := next((it for it in new if it not in taken and of(it, face)), None)) is None:
                continue
            taken.add(it)
            open_.remove(one)
            did[kind, how] += 1
            if kind == TOLD:
                waits[how].append(day.told[it] - day.seen[it][0])
    for how, face, seen, new in sorted(open_, key=lambda one: one[2]):
        # Whoever is told of as another one, or as not this one, is nobody of whom nothing was told.
        silent = lambda it: it not in day.was and it not in day.follows and not day.unlike[it] & set(day.chain(face, day.was))  # noqa: E731
        it = next((it for it in new if it not in taken and silent(it)), None)
        if it is None:
            did[OTHER if any(it not in taken for it in new) else NOBODY, how] += 1
            continue
        taken.add(it)
        did[SILENT, how] += 1
        did["near for less", how] += day.near[it][-1] - day.near[it][0] < BRIEF
        did["soon", how] += day.seen[it][0] - seen <= QUICK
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
        print(f"- · of the {did[SILENT, how]} of whom nothing was told: near for less than {BRIEF // 1000} s {did['near for less', how]}, came within {QUICK // 1000} s {did['soon', how]}")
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
    # The camera shut meanwhile, and a record that ends too soon.
    only(day(old, new, shut=(3, 9)), NOT[0])
    only(day(old, new, ends=50), NOT[1])
    # In a turn.
    only(day(("f1", 0.6, 0, 1, None), new, base=lambda at: min(max(at - s, 0) / 100, 15.0)), SILENT, how="in a turn")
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
