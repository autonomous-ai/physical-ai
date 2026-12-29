#!/usr/bin/env python3
"""A near face lost while the lamp turns its head: was it out of the picture at the top, or inside it while the head went fast? From a day's looks and joints. Counts only: no model, no name, no number of a face, no picture.

    where_lost.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with humans/faces/tracked and body/joint_states
    where_lost.py --moments FILE ...the same       writes the moments of *inside, the head slow* to FILE, for somebody to look at who has the pictures
    where_lost.py --test

Which faces: those `lost_in_a_turn.py` counts as *nobody there* 3 s later, and those with *another number* after being unseen for longer than the eyes hold it (`KEPT`). For each look that didn't have the face, from when it was last seen until the new
one came, the window ended or `KEPT` ms were over, whichever is first: its box moved by what the head turned since, across and up and down, as the eyes reckon it.
- *out at the top*: `OUT` or more of its height is above the picture. A box is cut at the picture's edge, so its height is that of its last whole look
- *out elsewhere*: the same at another edge
- *inside, the head fast*: `FAST` degrees a second or more over the 0.3 s around the look. In a thirtieth of a second that moves the picture by about 10 of its 1280 columns
- *inside, the head slow*: neither explains it. They turned away, went, or the finder missed them
A face counts for what more than half of its looks say; with no such half it is *some of each*. So a head that went fast and then stood still for longer explains nothing by its pace: a face would be found again once it stands.

And of every near face, lost or not, how often the very next look doesn't have it, by the same four. A face there under another number counts as found: one that wasn't there before, and for one face only.

**Bar, set before the run, for each stretch by itself, over 20 lost faces in a turn at least and 50 looks of a kind:**
- **out at the top**: at least half of the lost, and the next look misses a face there three times as often as one inside with the head slow
- **blurred**: at least half of the lost are inside with the head fast, and the next look misses a face there three times as often as with the head slow
- else **neither**, and a film has to say it. So it is where the two stretches say different things
*Inside with the head fast* is what a blurred picture would look like from here; that it is blurred, only a picture shows.
**Moments** (`--moments`, for the PM's Builder 3, #13122, 29 Dec): each with a number, from when to when the face wasn't found, and where it should have been then, as shares of the picture. In a mixed order, and without whether the head had turned: that is in `FILE.key`,
to be opened once all are judged. Both files are for the machine that has the pictures; only the sums leave it.

A new face is told at its second look, so the first look of a new number counts as one without the face.
"""
import argparse, bisect, collections, datetime, math, os, pathlib, random, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lost_in_a_turn as lt  # noqa: E402

ot = lt.ot
OUT, FAST, AROUND = 0.25, 30, 150
WHERE = ("out at the top", "out elsewhere", "inside, the head fast", "inside, the head slow")
MIXED, UNKNOWN, NONE = "some of each", "how the head stood isn't known", "no look before the new one came"
LOST = ("unseen for longer than it is held, then another number", lt.WHAT[3])


class Day:
    def __init__(self, rows, late):
        self.aims = [(at, aim) for at, topic, body in rows if topic == ot.JOINTS and (aim := lt.aim_of(body)) is not None]
        self.looks = [(at, {one["id"]: one for one in body.get("faces") or [] if one.get("id")}) for at, topic, body in rows if topic == lt.FACES]
        self.times = [at for at, _ in self.looks]
        self.late, self.high, tall = late, {}, {}
        for at, faces in self.looks:
            for face, one in faces.items():
                if one["ymin"] > 0 and one["ymax"] < 1:
                    tall[face] = one["ymax"] - one["ymin"]
                self.high[face, at] = max(tall.get(face, 0), one["ymax"] - one["ymin"])

    def aim(self, at):
        at -= self.late
        n = bisect.bisect_left(self.aims, (at,))
        near = min(self.aims[max(n - 1, 0):n + 1], key=lambda one: abs(one[0] - at), default=None)
        return near if near and abs(near[0] - at) <= lt.FRESH else None

    def moved(self, face, seen, at):
        """The whole box of a face last seen at `seen`, where it would be in the look at `at`."""
        one, was, now = self.looks[bisect.bisect_left(self.times, seen)][1][face], self.aim(seen), self.aim(at)
        if was is None or now is None:
            return None
        across, down = (was[1][0] - now[1][0]) / (2 * ot.HALF), (was[1][1] - now[1][1]) / (2 * lt.HIGH)
        high = self.high[face, seen]
        # Cut at the top its lower edge is the true one, else its upper one.
        top = one["ymax"] - high if one["ymin"] <= 0 else one["ymin"]
        return {"xmin": one["xmin"] + across, "xmax": one["xmax"] + across, "ymin": top + down, "ymax": top + high + down}

    def found(self, faces, at, some, then, known):
        """Which faces of the look at `at` are there in the next one under another number. One that was known before is itself there, and nobody else; the others stand for one face each, the likest pair first."""
        pairs = [(lt.shared(box, it), face, new) for face in faces if face not in some and (box := self.moved(face, at, then)) for new, it in some.items() if new not in known]
        theirs = {}
        for share, face, new in sorted(pairs, reverse=True):
            if share >= lt.SAME and face not in theirs and new not in theirs.values():
                theirs[face] = new
        return theirs

    def where(self, face, seen, at):
        box, before, after = self.moved(face, seen, at), self.aim(at - AROUND), self.aim(at + AROUND)
        if box is None or before is None or after is None or after[0] <= before[0]:
            return UNKNOWN
        high, wide = box["ymax"] - box["ymin"], box["xmax"] - box["xmin"]
        if -box["ymin"] >= OUT * high:
            return WHERE[0]
        if box["ymax"] - 1 >= OUT * high or max(-box["xmin"], box["xmax"] - 1) >= OUT * wide:
            return WHERE[1]
        fast = math.dist(before[1], after[1]) * 1000 / (after[0] - before[0])
        return WHERE[2] if fast >= FAST else WHERE[3]


def count(rows, moments=None):
    lost, did = [], collections.Counter()
    late = next(key[1] for key in lt.count(rows, lost) if isinstance(key, tuple) and key[0] == "late")
    day = Day(rows, late)
    for what, how, face, seen, came, until in lost:
        if what == lt.WHAT[1] and came - seen > lt.KEPT:
            what = LOST[0]
        elif what != LOST[1]:
            continue
        ends = min(until + 1, came or until + 1, seen + lt.KEPT + 1)
        without = [day.where(face, seen, at) for at in day.times[bisect.bisect_right(day.times, seen):bisect.bisect_left(day.times, ends)]]
        most, times = collections.Counter(without).most_common(1)[0] if without else (NONE, 1)
        did[what, how, most if times * 2 > len(without) else MIXED] += 1
        if moments is not None and most == WHERE[3] and times * 2 > len(without):
            span = day.times[bisect.bisect_right(day.times, seen):bisect.bisect_left(day.times, came or until + 1)]
            # One place alone, in the middle: two would show by themselves whether the head turned.
            moments.append((how, span[0], span[-1], day.moved(face, seen, span[len(span) // 2])))
    known = set()
    for (at, faces), (then, some) in zip(day.looks, day.looks[1:]):
        known |= set(faces)
        if then - at > lt.KEPT:
            continue
        found = day.found(faces, at, some, then, known)
        for face, one in faces.items():
            if one["ymax"] - one["ymin"] < lt.NEAR:
                continue
            where = day.where(face, at, then)
            did["looks", where] += 1
            did["missed", where] += face not in some and face not in found
    return did


def write(name, moments):
    """The list, and beside it the key. Always in the same order for the same day."""
    moments = sorted(moments, key=lambda one: one[1:3])
    random.Random(1).shuffle(moments)
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ot.ZONE).strftime("%H:%M:%S.%f")[:-3]  # noqa: E731
    place = lambda box: f"{(box['xmin'] + box['xmax']) / 2:.2f} across, {(box['ymin'] + box['ymax']) / 2:.2f} down, {box['ymax'] - box['ymin']:.2f} high" if box else "not known"  # noqa: E731
    lists = {name: ["| nr | not found from | to | where it should be, about | there · turned away · gone · covered |", "|---:|---|---|---|---|"], f"{name}.key": ["| nr | the head |", "|---:|---|"]}
    for n, (how, first, last, box) in enumerate(moments, 1):
        lists[name].append(f"| {n} | {clock(first)} | {clock(last)} | {place(box)} | |")
        lists[f"{name}.key"].append(f"| {n} | {how} |")
    for path, lines in lists.items():
        with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as file:
            file.write("\n".join(lines) + "\n")


def verdict(did):
    every = {where: sum(did[what, "in a turn", where] for what in LOST) for where in (*WHERE, MIXED, UNKNOWN, NONE)}
    known = sum(every[where] for where in (*WHERE, MIXED))
    if known < 20:
        return "too few to say"
    slow = WHERE[3]
    for where, says in ((WHERE[0], "**out at the top**"), (WHERE[2], "**blurred**, or something else that comes with a fast head")):
        if every[where] * 2 < known:
            continue
        if min(did["looks", where], did["looks", slow]) < 50:
            return f"half and more are {where}, but too few looks to say that it is why"
        if did["missed", where] and did["missed", where] * did["looks", slow] >= 3 * did["missed", slow] * did["looks", where]:
            return says
    return "**neither**: a film has to say it"


def show(did):
    print("| a near face lost, where it would have been | " + " | ".join(f"{what}: {how}" for what in LOST for how in ("in a turn", "still")) + " |\n|---|" + "---:|" * 4)
    for where in (*WHERE, MIXED, UNKNOWN, NONE):
        print(f"| {where} | " + " | ".join(str(did[what, how, where]) for what in LOST for how in ("in a turn", "still")) + " |")
    print("\n| every near face: the next look | looks | doesn't have it | of 100 |\n|---|---:|---:|---:|")
    for where in (*WHERE, UNKNOWN):
        looks, missed = did["looks", where], did["missed", where]
        print(f"| {where} | {looks} | {missed} | {100 * missed / looks if looks else 0:.1f} |")
    print(f"\n- why a face is lost in a turn, by this stretch: {verdict(did)}")


def test():
    s = 1000

    def day(tilt, *faces, base=lambda at: 0.0, picture=0.0):
        """`tilt(ms)` and `base(ms)` in degrees; `faces`: number, its upper edge as the head stands at 0, from when to when. `picture`: how high the picture goes over it."""
        rows = [(at, ot.JOINTS, {"name": ["base_yaw", "head_pitch", "shoulder", "elbow"], "position": [math.radians(base(at)), math.radians(tilt(at)), 0.0, 0.0]}) for at in range(0, 7 * s, 50)]
        for at in range(0, 7 * s, 250):
            there = []
            for face, top, since, until in faces:
                up = top - tilt(at) / (2 * lt.HIGH)
                x = 0.5 - base(at) / (2 * ot.HALF)
                if since <= at < until and up + 0.2 > 0.02:
                    there.append({"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": max(up, 0.0), "ymax": up + 0.2, "follows": None})
            rows.append((at + 5, lt.FACES, {"faces": there}))
        return sorted(rows, key=lambda row: row[0])

    def only(did, what, how, where):
        got = {key: n for key, n in did.items() if key[0] in LOST and n}
        assert got == {(what, how, where): 1}, got
    turns = lambda at: 0.0 if at < s else min((at - s) / 100, 12.0)  # noqa: E731
    tilts = lambda at: 0.0 if at < s else min((at - s) / 20, 40.0)  # noqa: E731
    # Tilted away from under it: out at the top, though the last look had only its lower half.
    did = count(day(tilts, ("a", 0.1, 0, 7 * s), base=turns))
    only(did, LOST[1], "in a turn", WHERE[0])
    # The same face where the picture still has it: a fast head, one that stops halfway, and a slow one.
    fast = lambda at, far: 0.0 if at < s else min((at - s) / 25, far)  # noqa: E731
    only(count(day(lambda at: 0.0, ("a", 0.4, 0, 1200), base=lambda at: fast(at, 58.0))), LOST[1], "in a turn", WHERE[2])
    only(count(day(lambda at: 0.0, ("a", 0.4, 0, 1200), base=lambda at: fast(at, 30.0))), LOST[1], "in a turn", WHERE[3])
    # Half of its looks and no more; and two thirds of those within `KEPT`, though half of the window's.
    only(count(day(lambda at: 0.0, ("a", 0.4, 0, 1200), base=lambda at: fast(at, 35.0))), LOST[1], "in a turn", MIXED)
    only(count(day(lambda at: 0.0, ("a", 0.4, 0, 1200), base=lambda at: fast(at, 45.0))), LOST[1], "in a turn", WHERE[2])
    only(count(day(lambda at: 0.0, ("a", 0.4, 0, 1200), base=turns)), LOST[1], "in a turn", WHERE[3])
    # Last seen with its upper part cut off: its height is that of a look that had it whole.
    only(count(day(lambda at: 0.0 if at < s else min((at - s) / 50, 18.0), ("a", 0.1, 0, 2 * s), base=turns)), LOST[1], "in a turn", WHERE[0])
    only(count(day(lambda at: 0.0, ("a", 0.4, 0, 1200))), LOST[1], "still", WHERE[3])
    cut = Day(day(lambda at: at / 100, ("a", 0.1, 0, 7 * s)), 0).moved("a", 1_505, 1_505)
    assert abs(cut["ymin"] - (0.1 - 15 / (2 * lt.HIGH))) < 1e-6 and abs(cut["ymax"] - cut["ymin"] - 0.2) < 1e-6, cut
    # Unseen for 1.55 s and there again under another number; sooner than that isn't lost by time.
    only(count(day(lambda at: 0.0, ("b", 0.4, 0, 1200), ("c", 0.4, 2750, 7 * s), base=turns)), LOST[0], "in a turn", WHERE[3])
    did = count(day(lambda at: 0.0, ("b", 0.4, 0, 1200), ("c", 0.4, 2000, 7 * s), base=turns))
    assert not [key for key, n in did.items() if key[0] in LOST and n], did
    # A face kept is missed in no look, and one under another number at once is found.
    did = count(day(lambda at: 0.0, ("b", 0.4, 0, 1200), ("c", 0.4, 1200, 7 * s)))
    assert did["looks", WHERE[3]] == 27 and not did["missed", WHERE[3]], did
    did = count(day(lambda at: 0.0, ("a", 0.4, 0, 1200)))
    assert (did["looks", WHERE[3]], did["missed", WHERE[3]]) == (5, 1), did
    # Its moment: from the first look without it to the window's end, with its place; and none of one that is out at the top.
    moments = []
    count(day(lambda at: 0.0, ("a", 0.4, 0, 1200), base=turns), moments)
    (how, first, last, box), = moments
    assert (how, first, last) == ("in a turn", 1_255, 3_005) and abs(box["ymin"] - 0.4) < 1e-6 and 0.35 < box["xmin"] < 0.45, moments
    count(day(tilts, ("a", 0.1, 0, 7 * s), base=turns), moments)
    assert len(moments) == 1, moments
    with tempfile.TemporaryDirectory() as folder:
        write(f"{folder}/list", moments * 3)
        told, key = (pathlib.Path(f"{folder}/list{end}").read_text() for end in ("", ".key"))
        assert told.count("\n") == key.count("\n") == 5 and "turn |" not in told and key.count("in a turn") == 3, told
    # Learn's two: B stays and A beside it goes, so A is missed; and one new face halfway between two that went stands for one of them.
    def beside(then):
        rows = [(at, ot.JOINTS, {"name": ["base_yaw", "head_pitch", "shoulder", "elbow"], "position": [0.0] * 4}) for at in range(0, s, 50)]
        box = lambda face, x: {"id": face, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.4, "ymax": 0.6, "follows": None}  # noqa: E731
        rows += [(105, lt.FACES, {"faces": [box("a", 0.47), box("b", 0.53)]}), (355, lt.FACES, {"faces": [box(face, x) for face, x in then]})]
        did = count(sorted(rows, key=lambda row: row[0]))
        return did["looks", WHERE[3]], did["missed", WHERE[3]]
    assert beside([("b", 0.53)]) == (2, 1), beside([("b", 0.53)])
    assert beside([("c", 0.5)]) == (2, 1), beside([("c", 0.5)])
    assert beside([("c", 0.47), ("d", 0.53)]) == (2, 0)
    # The bar, on made counts.
    made = lambda top, quick, slow, looks: collections.Counter({(LOST[1], "in a turn", WHERE[0]): top, (LOST[1], "in a turn", WHERE[2]): quick, (LOST[1], "in a turn", WHERE[3]): slow, **looks})  # noqa: E731
    looks = {("looks", WHERE[0]): 100, ("missed", WHERE[0]): 60, ("looks", WHERE[2]): 100, ("missed", WHERE[2]): 30, ("looks", WHERE[3]): 1000, ("missed", WHERE[3]): 50}
    assert verdict(made(12, 5, 5, looks)) == "**out at the top**"
    assert verdict(made(5, 12, 5, looks)).startswith("**blurred**")
    assert verdict(made(8, 8, 8, looks)).startswith("**neither**")
    assert verdict(made(9, 5, 5, looks)) == "too few to say"
    assert verdict(made(12, 5, 5, {**looks, ("missed", WHERE[0]): 14})).startswith("**neither**"), "missed as often where nothing hides it"
    assert "too few looks" in verdict(made(12, 5, 5, {**looks, ("looks", WHERE[0]): 49}))
    show(did)
    print("test: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--moments", metavar="FILE")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    if not (args.since and args.to and args.files):
        ask.error("--from, --to and a file")
    day = args.day or datetime.datetime.now(ot.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    rows = (one for name in args.files for one in ot.messages(name, (lt.FACES,)) if one[1] in (lt.FACES, ot.JOINTS) and ends[0] <= one[0] <= ends[1])
    moments = []
    show(count(sorted(rows, key=lambda one: one[0]), moments))
    if args.moments:
        write(args.moments, moments)
        print(f"- {len(moments)} moments to look at, {sum(one[0] == 'in a turn' for one in moments)} of them in a turn")


if __name__ == "__main__":
    main()
