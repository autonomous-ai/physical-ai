#!/usr/bin/env python3
"""Somebody's face is lost and one is found: would it say who they are, that they sit in the same direction in the room? And had the lamp's head turned more often then than at any
other moment?

    where_they_sat.py BUS*.jsonl.gz [--day 2026-12-30 --from 10:21 --to 12:30]
    where_they_sat.py --test

The direction: where the face lay in the picture, with where the camera pointed added (`head_settle::picture_moved`, the same reckoning the eyes go by), so a turn of the head changes
nothing in it. In widths of the picture. For each visit begun anew the lost one nearest by it is the guess. **Who it was** is the world's own word later on (`people[].ids`), as in
`two_at_once.py`; where nobody can say it is in no share.

**A second guess, set on 30 December at 14:25 after the first had failed on that day's morning (3 right, 21 wrong), and to be judged by other hours than those:** of all lost ones within
half a face's width in that direction, the one that was seen last. Whoever has begun anew five times has left five visits at one place, and the nearest of them is any of the five.

Reads `world/state`, `humans/faces/tracked`, `body/now` and `body/joint_states`, whole. Prints counts alone: no name, no id, no place.
"""
import bisect, collections, math, sys

import two_at_once
import why_anew
from why_anew import STAY

EDGE = 2 * 760 * math.tau / 4096  # `head_settle::CAMERA_TURN`: from one edge of the picture to the other, in radians of the base's yaw
STEPS = (0.5, 1, 2, 4)  # how far apart, in widths of the face


class Sat(two_at_once.Pairs):
    def __init__(self):
        super().__init__()
        self.yaw, self.wide, self.sat, self.guess, self.newest, self.looks = None, {}, {}, {}, {}, []

    def joints(self, body):
        names, at = body.get("name") or [], body.get("position") or []
        if "base_yaw" in names and len(at) == len(names):
            self.yaw = at[names.index("base_yaw")]

    def faces(self, body):
        super().faces(body)
        self.wide = {one["id"]: one["xmax"] - one["xmin"] for one in body.get("faces") or []}

    def take(self, world):
        at, was = int(world.get("at_ms") or 0) * 1000, len(self.born)
        people = {(one.get("visit") or {}).get("id"): one for one in world.get("people") or []}
        people.pop(None, None)
        self.last_seen = dict(self.last)
        lost = [v for v, t in self.last.items() if v not in people and at - t < STAY]
        super().take(world)
        now = {}
        for visit, one in people.items():
            seen = [i for i in [one.get("track"), *(one.get("ids") or [])] if i in self.at_x]
            if seen and self.yaw is not None:
                now[visit] = (self.at_x[seen[-1]] + self.yaw / EDGE, max(self.wide[seen[-1]], 0.01))
        for visit, _, _ in self.born[was:]:
            if visit in now:
                place, wide = now[visit]
                near = sorted((abs(self.sat[one][0] - place) / max(wide, self.sat[one][1]), one) for one in lost if one in self.sat)
                self.guess[visit] = near[:2]
                there = [one for far, one in near if far <= STEPS[0]]
                self.newest[visit] = (max(there, key=self.last_seen.get), len(there)) if there else (None, 0)
        self.sat.update(now)
        if people and (not self.looks or at - self.looks[-1] >= 1_000_000):
            self.looks.append(at)

    def moved_in(self, start, end):
        """Whether the head moved at some time from `start` to `end`."""
        n = bisect.bisect_right(self.starts, end)
        return any(to >= start for _, to in self.moved[max(0, n - 3):n])

    def base(self):
        """Of the visits begun anew how many had a move in their window, and how many would by chance: a window as long at each second with somebody in view."""
        # A lamp that began anew has another clock: then its moves aren't in the order of their times.
        self.moved.sort()
        self.starts = [start for start, _ in self.moved]
        had, chance, n = 0, 0.0, 0
        shares = {}
        for visit, way, _ in self.born:
            if way not in ("two new", "two lost", "one for one"):
                continue
            long = round(self.told[visit][2], 1) + two_at_once.NEAR / 1e6
            if long not in shares:
                shares[long] = sum(self.moved_in(at - long * 1e6, at) for at in self.looks) / max(len(self.looks), 1)
            had, chance, n = had + self.told[visit][0], chance + shares[long], n + 1
        return had, chance, n

    def says(self):
        table = collections.Counter()
        for visit, way, _ in self.born:
            if way not in ("two new", "two lost", "one for one") or not self.guess.get(visit):
                continue
            (far, who), rest = self.guess[visit][0], self.guess[visit][1:]
            was, beside = self.known(visit)
            step = next((n for n, most in enumerate(STEPS) if far <= most), len(STEPS))
            alone = "one" if not rest or rest[0][0] > 2 * max(far, 0.5) else "two"
            what = "right" if was == who else "wrong" if was is not None or who in beside else "open"
            table[step, alone, what] += 1
        had, chance, n = self.base()
        out = [f"{n} visits begun anew with somebody lost: the head had moved in {had}; by chance, in windows as long, it would have in {chance:.0f}", ""]
        out += ["| the nearest lost one sat, by the direction | right | wrong | nobody can say | right, where another one sat about as near | wrong | nobody can say |", "|---|" + "---:|" * 6]
        names = ["within half a face's width", "within one", "within two", "within four", "further off"]
        for step, name in enumerate(names):
            out.append(f"| {name} | " + " | ".join(str(table[step, alone, what]) for alone in ("one", "two") for what in ("right", "wrong", "open")) + " |")
        second = collections.Counter()
        for visit, way, _ in self.born:
            if way in ("two new", "two lost", "one for one") and visit in self.newest:
                who, there = self.newest[visit]
                was, beside = self.known(visit)
                what = "none" if who is None else "right" if was == who else "another" if was is not None else "beside" if who in beside else "open"
                second[what, min(there, 3)] += 1
        out += ["", "| **the second guess:** the one seen last, of the lost ones in that direction | one was there | two | three and more |", "|---|---:|---:|---:|"]
        for what, says in (("right", "right"), ("another", "wrong: another one's visit went on"), ("beside", "wrong: that one is there again beside it"), ("open", "nobody can say")):
            out.append(f"| {says} | " + " | ".join(str(second[what, n]) for n in (1, 2, 3)) + " |")
        out.append(f"| nobody had sat there | {second['none', 0]} | | |")
        # The verdict goes by those alone whose own visit is known: a right guess shows by that and nothing else, and a wrong one would show by the other one's return as well,
        # so up to twice as often. Counted together, a guess that is right in 95 of 100 came out at 93 and a tossed coin at 31 to 37 (Mirror PM, 30 December).
        good, bad, beside = (sum(second[what, n] for n in (1, 2, 3)) for what in ("right", "another", "beside"))
        out.append(f"\n**{good} right, {bad} wrong, by whose visit went on**" + ("" if good + bad >= 20 else ": under 20, too few to go by") + f"; beside it {beside} wrong by the other one's return, in no share")
        return "\n".join(out)


def test():
    def play(looks):
        """Each look: second, the base's yaw in pictures' widths, then (visit's track, since when, where in the picture, further ids)."""
        sat = Sat()
        yaw = 0
        for second, turned, *people in looks:
            sat.joints({"name": ["base_yaw"], "position": [turned * EDGE]})
            sat.at = 1_000_000_000 + int(second * 1e6) - 1000  # the body speaks just before the world
            sat.body({"other": turned != yaw})
            yaw = turned
            sat.faces({"faces": [{"id": t, "xmin": x - 0.05, "xmax": x + 0.05} for t, _, x, *_ in people]})
            sat.take({"at_ms": 1_000_000 + int(second * 1000), "people": [{"track": t, "ids": [t, *ids], "visit": {"id": f"visit-{int(s * 1e6)}-{t}"}} for t, s, _, *ids in people]})
        return sat

    o = 1000
    a, b = ("a", o, 0.3), ("b", o, 0.7)
    # The head turns by a fifth of a picture: both lie a fifth further left, and only the second comes into view at first.
    told = play([(0, 0, a, b), (3, 0.2), (5, 0.2, ("d", o + 5, 0.5)), (7, 0.2, ("b", o, 0.5, "d"))]).says()
    assert "| within half a face's width | 1 | 0 | 0 | 0 | 0 | 0 |" in told, told
    # By the picture alone it would have been the first: 0.5 is as near to 0.3 as to 0.7, and 0.35 nearer.
    told = play([(0, 0, a, b), (3, 0.35), (5, 0.35, ("d", o + 5, 0.35)), (7, 0.35, ("b", o, 0.35, "d"))]).says()
    assert "| within half a face's width | 1 | 0 | 0 | 0 | 0 | 0 |" in told, told
    # They changed places.
    told = play([(0, 0, a, b), (3, 0), (5, 0, ("d", o + 5, 0.3)), (7, 0, ("b", o, 0.3, "d"))]).says()
    assert "| within half a face's width | 0 | 1 | 0 | 0 | 0 | 0 |" in told, told
    # Two sat close together.
    told = play([(0, 0, a, ("b", o, 0.32)), (3, 0), (5, 0, ("d", o + 5, 0.32)), (7, 0, ("b", o, 0.32, "d"))]).says()
    assert "| within half a face's width | 0 | 0 | 0 | 1 | 0 | 0 |" in told, told
    # Somebody began anew twice at one place: the last of the two is the one that goes on.
    told = play([(0, 0, a, b), (3, 0, b), (5, 0, b, ("c", o + 5, 0.3)), (8, 0, b), (10, 0, b, ("d", o + 10, 0.301)), (12, 0, b, ("c", o + 5, 0.3, "d"))]).says()
    assert "| right | 0 | 1 | 0 |" in told and "**1 right, 0 wrong, by whose visit went on**" in told, told
    # They changed places, and only the other one is known later: wrong, and in no share.
    # The clock began anew in between: the moves before it are still found.
    sat = Sat()
    sat.moved, sat.looks = [[900, 910], [10, 20], [30, 40]], [905, 15]
    sat.base()
    assert sat.moved_in(900, 905) and sat.moved_in(15, 15) and not sat.moved_in(21, 29)
    told = play([(0, 0, a, b), (3, 0), (5, 0, ("d", o + 5, 0.3), ("e", o + 5, 0.7)), (7, 0, ("d", o + 5, 0.3), ("a", o, 0.7, "e"))]).says()
    assert "**0 right, 1 wrong, by whose visit went on**" in told and "beside it 1 wrong" in told, told
    # The head moved once in a hundred seconds, and just as they were lost: 1 beside next to nothing by chance.
    looks = [(n, 0, a, b) for n in range(100)] + [(100, 0.2), (100.2, 0.2), (100.4, 0.2, ("c", o + 100.4, 0.5))]
    had, chance, n = play(looks).base()
    assert (had, n) == (1, 1) and chance < 0.05, (had, chance, n)
    print("ok")


def main():
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        return test()
    sat = Sat()
    takes = {"world/state": sat.take, "humans/faces/tracked": sat.faces, "body/now": sat.body, "body/joint_states": sat.joints}
    read = collections.Counter()
    for topic, body in why_anew.read(paths, tuple(takes), *span):
        read[topic] += 1
        takes[topic](body)
    if missing := [topic for topic in takes if not read[topic]]:
        sys.exit(f"NOTHING READ of {', '.join(missing)}")
    print(sat.says())


if __name__ == "__main__":
    main()
