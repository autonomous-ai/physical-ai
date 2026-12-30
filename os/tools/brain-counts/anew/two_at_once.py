#!/usr/bin/env python3
"""Where two or more faces are lost or found in one look, each begins a visit anew (`why_anew.py`: three in four of them). Did the lamp's own head turn
just then? And does left and right say who is who, held against those of whom it is known in the end?

    two_at_once.py BUS*.jsonl.gz [--day 2026-12-30 --from 10:21 --to 12:30]
    two_at_once.py --test

Reads `world/state`, `humans/faces/tracked` and `body/now`, whole. Prints counts alone: no name, no id, no place.
**What is known in the end,** by the world itself: the new one's number stands among those of the lost one's visit (`people[].ids`), as a print or a name knew them again: it was them.
Or that one is there again beside the new one: it was another. Of the others nobody can say, and they are in no share.
**The guess that is tried:** as many new as lost: the first from the left is the first from the left. Fewer or more: none is made.
"""
import collections, sys

import why_anew
from why_anew import STAY

NEAR = 1_000_000  # a head that rested for longer before they were lost had no part in it


class Pairs(why_anew.Count):
    def __init__(self):
        super().__init__()
        self.at_x, self.x, self.moved = {}, {}, []  # an eyes' id -> where; a visit -> where it was last; when the head moved: [from, to]
        self.of = {}  # an eyes' id -> the visit that began anew under it
        self.was = {}  # a visit begun anew -> whose it was, once known
        self.told = {}  # visit -> (moved, whom left and right say it is, how long the lost ones were gone)

    def faces(self, body):
        self.at_x = {one["id"]: (one["xmin"] + one["xmax"]) / 2 for one in body.get("faces") or []}

    def body(self, body):
        at = self.at or 0
        if body.get("ask") or body.get("reflex") or body.get("other"):
            if self.moved and at - self.moved[-1][1] < 1_500_000:
                self.moved[-1][1] = at
            else:
                self.moved.append([at, at])

    def take(self, world):
        at = int(world.get("at_ms") or 0) * 1000
        was = len(self.born)
        people = {(one.get("visit") or {}).get("id"): one for one in world.get("people") or []}
        people.pop(None, None)
        here = {}
        for visit, one in people.items():
            seen = [self.at_x[i] for i in [one.get("track"), *(one.get("ids") or [])] if i in self.at_x]
            if seen:
                here[visit] = seen[-1]
        for visit, one in people.items():
            for number in one.get("ids") or []:
                mine = self.of.get(number)
                if mine and mine != visit:
                    self.was.setdefault(mine, visit)
        lost = {v: t for v, t in self.last.items() if v not in people and at - t < STAY}
        super().take(world)
        born = self.born[was:]
        for visit, *_ in born:
            self.of[people[visit].get("track")] = visit
        if born:
            newest = max(lost.values(), default=at)
            moved = any(to >= newest - NEAR and start <= at for start, to in self.moved[-20:])
            gone = sorted((v for v, t in lost.items() if t == newest and v in self.x), key=self.x.get)
            new = sorted((v for v, *_ in born if v in here), key=here.get)
            pairs = dict(zip(new, gone)) if len(new) == len(gone) == len(born) else {}
            for visit, *_ in born:
                self.told[visit] = (moved, pairs.get(visit), (at - newest) / 1e6)
        self.x.update(here)

    def known(self, visit):
        """Who it was, by what came: whose visit has its number now, and which of the lost ones were back beside it."""
        began = self.first[visit]
        beside = {one for one, backs in self.back.items() for at, _, there in backs if one != visit and began <= at < began + STAY and visit in there}
        return self.was.get(visit), beside

    def says(self):
        rows = collections.Counter()
        right = collections.Counter()
        for visit, way, before in self.born:
            moved, guess, _ = self.told[visit]
            rows[way, moved] += 1
            if way not in ("two new", "two lost"):
                continue
            was, beside = self.known(visit)
            if was is None and not beside:
                right["nobody can say", moved] += 1
            elif guess is None:
                right["known, and no guess is made", moved] += 1
            elif was is not None:
                right["right" if guess == was else "wrong: another of the lost", moved] += 1
            else:
                right["wrong: it was somebody else" if guess in beside else "known, but not of the one guessed", moved] += 1
        out = ["| begun anew | its head had moved | it hadn't |", "|---|---:|---:|"]
        out += [f"| {way}: {says} | {rows[way, True]} | {rows[way, False]} |" for way, says in why_anew.WAYS.items()]
        out += ["", "| two at once: left is left, right is right | its head had moved | it hadn't |", "|---|---:|---:|"]
        for what in ("right", "wrong: another of the lost", "wrong: it was somebody else", "known, but not of the one guessed", "known, and no guess is made", "nobody can say"):
            out.append(f"| {what} | {right[what, True]} | {right[what, False]} |")
        good = right["right", True] + right["right", False]
        bad = sum(n for (what, _), n in right.items() if what.startswith("wrong"))
        out.append(f"\n**{good} right, {bad} wrong**" + ("" if good + bad >= 20 else ": under 20, too few to go by"))
        return "\n".join(out)


def test():
    def play(moves, *looks):
        """Each look: second, then (visit's track, since when, where)."""
        pairs = Pairs()
        for second, *people in looks:
            at = 1_000_000_000 + int(second * 1e6)
            for start in moves:
                if start <= second:
                    pairs.at = 1_000_000_000 + int(start * 1e6)
                    pairs.body({"other": True})
            moves = [start for start in moves if start > second]
            pairs.faces({"faces": [{"id": t, "xmin": x, "xmax": x} for t, _, x, *_ in people]})
            pairs.take({"at_ms": at // 1000, "people": [{"track": t, "ids": [t, *ids], "visit": {"id": f"visit-{int(s * 1e6)}-{t}"}} for t, s, _, *ids in people]})
        return pairs.says()

    o = 1000
    a, b = ("a", o, 0.3), ("b", o, 0.7)
    a2, b2 = ("a", o, 0.1, "c"), ("b", o, 0.5, "d")
    c, d = ("c", o + 5, 0.1), ("d", o + 5, 0.5)
    # The head turns, both are lost and found anew further left; two seconds later the prints know both.
    told = play([2.5], (0, a, b), (3,), (5, c, d), (7, a2, b2), (80, a2, b2))
    assert "| right | 2 | 0 |" in told and "**2 right, 0 wrong**: under 20" in told, told
    # They had changed places.
    told = play([2.5], (0, a, b), (3,), (5, c, d), (7, ("a", o, 0.5, "d"), ("b", o, 0.1, "c")))
    assert "| wrong: another of the lost | 2 | 0 |" in told, told
    # The head rested. One of the new ones was somebody else: the lost one is there beside them.
    told = play([], (0, a, b), (3,), (5, c, d), (7, c, d, a), (80, c, d))
    assert "| wrong: it was somebody else | 0 | 1 |" in told and "two new: two or more new faces in one look | 0 | 2 |" in told, told
    # One of the lost ones is there again, and the new one was taken for the other: nothing is known against it, and nothing for it.
    told = play([], (0, a, b), (3,), (5, c, d), (7, d, a), (80, d, a))
    assert "| known, but not of the one guessed | 0 | 1 |" in told and "**0 right, 0 wrong**" in told, told
    # One comes, two were lost: no guess.
    told = play([], (0, a, b), (3,), (5, c), (7, a2))
    assert "| known, and no guess is made | 0 | 1 |" in told, told
    print("ok")


def main():
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        return test()
    pairs = Pairs()
    takes = {"world/state": pairs.take, "humans/faces/tracked": pairs.faces, "body/now": pairs.body}
    read = collections.Counter()
    for topic, body in why_anew.read(paths, tuple(takes), *span):
        read[topic] += 1
        takes[topic](body)
    if missing := [topic for topic in takes if not read[topic]]:
        sys.exit(f"NOTHING READ of {', '.join(missing)}")
    print(pairs.says())


if __name__ == "__main__":
    main()
