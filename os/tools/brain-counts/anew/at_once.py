#!/usr/bin/env python3
"""How many people are here, by how many faces were in one look together: how often would that number change, and beside it how often a face "came" or "went" by `world/events`?

    at_once.py BUS*.jsonl.gz [--day 2026-12-30 --from 10:21 --to 12:30]
    at_once.py --test

Two faces in one look are two people, whatever numbers they have, and a head that turns and loses both changes nothing in that. **The number goes up** once so many have been in view together without a
break for the hold, and **down** once so many haven't been together, for a hold, within the last minute (`STAY_US`, as long as a stay lasts in `pai-world`). Four holds are tried, each with every face
and with those alone that are near the lamp (`NEAR_SHARE`). And a fifth way: the 2 s needn't be without a break, they may be gathered within `WITHIN` seconds (Mirror PM).

**A number that hardly changes may be right, or blind** to a second one who is seen for a second at a time. So beside each way stands how much of the time it said fewer than had been in one look
together within the last minute. One look can show a face that is none, so a little of that is well; much of it is a number that never learnt of them.

Reads `humans/faces/tracked` and `world/events`, whole, by the time each was sent. Prints counts alone: no name, no id, no time.
"""
import collections, sys

import why_anew

STAY = 60.0
NEAR = 0.14  # `NEAR_SHARE` in `pai-world`: of the picture's height
HOLDS = (0.5, 1, 2, 5)
WITHIN = 10.0
GAP = 2.0  # looks further apart than this: nobody watched


class Number:
    """The rule itself, as `pai-world` would have it."""

    def __init__(self, hold):
        self.hold, self.since, self.last, self.n = hold, {}, {}, 0
        self.ups, self.downs, self.at = 0, 0, None

    def look(self, at, seen):
        if self.at is not None and not 0 <= at - self.at <= GAP:
            self.since = {}
        self.at = at
        for k in list(self.since):
            if k > seen:
                del self.since[k]
        for k in range(1, seen + 1):
            if at - self.since.setdefault(k, at) >= self.hold:
                self.last[k] = at
        n = max((k for k, last in self.last.items() if at - last < STAY), default=0)
        was, now = max(self.n, 1), max(n, 1)  # none and one are the same to a thought: "somebody is here" says that
        self.ups, self.downs, self.n = self.ups + (now > was), self.downs + (now < was), n


def shows(face):
    """Whom `pai-world` counts: 0.70 sure, or a tenth of the picture tall."""
    return (face.get("confidence") or 0) >= 0.7 or face["ymax"] - face["ymin"] >= 0.1


class Gathered(Number):
    """The same, but that the hold is the time so many were in view together within the last `WITHIN` seconds, breaks or none."""

    def __init__(self, hold):
        super().__init__(hold)
        self.looks, self.sums = collections.deque(), collections.Counter()  # when, how long since the look before, how many in both

    def look(self, at, seen):
        long = at - self.at if self.at is not None and 0 <= at - self.at <= GAP else 0
        both = min(seen, self.looks[-1][3]) if self.looks else 0
        self.at = at
        self.looks.append((at, long, both, seen))
        self.sums[both] += long
        while at - self.looks[0][0] > WITHIN:
            _, gone, many, _ = self.looks.popleft()
            self.sums[many] -= gone
        for k in range(1, seen + 1):
            if sum(long for many, long in self.sums.items() if many >= k) >= self.hold - 1e-6:
                self.last[k] = at
        n = max((k for k, last in self.last.items() if at - last < STAY), default=0)
        was, now = max(self.n, 1), max(n, 1)  # none and one are the same to a thought: "somebody is here" says that
        self.ups, self.downs, self.n = self.ups + (now > was), self.downs + (now < was), n


class Hours:
    def __init__(self):
        self.numbers = {(near, hold): Number(hold) for near in (False, True) for hold in HOLDS}
        self.numbers |= {(near, f"2 s in all of {WITHIN:.0f}"): Gathered(2) for near in (False, True)}
        self.seen = {near: Number(0) for near in (False, True)}  # so many were in one look within the last minute
        self.fewer = collections.Counter()
        self.looked, self.last, self.events = 0.0, None, collections.Counter()
        self.together = collections.Counter()  # how long so many were in view, in seconds

    def faces(self, at, body):
        faces = [one for one in body.get("faces") or [] if shows(one)]
        near = sum(one["ymax"] - one["ymin"] >= NEAR for one in faces)
        if self.last is not None and 0 <= at - self.last[0] <= GAP:
            self.looked += at - self.last[0]
            self.together[self.last[1]] += at - self.last[0]
            for way, number in self.numbers.items():
                self.fewer[way] += (at - self.last[0]) * (number.n < self.seen[way[0]].n)
        self.last = at, len(faces)
        for only_near, number in self.seen.items():
            number.look(at, near if only_near else len(faces))
        for (only_near, _), number in self.numbers.items():
            number.look(at, near if only_near else len(faces))

    def told(self):
        hours = max(self.looked / 3600, 1e-9)
        out = [f"{hours:.2f} h looked at; in view together: " + ", ".join(f"{n} for {100 * long / max(self.looked, 1e-9):.0f} of 100" for n, long in sorted(self.together.items())), ""]
        out += ["| the number of people here, from one on, an hour | goes up | goes down | of 100 of the time it said fewer than were in one look within the last minute |", "|---|---:|---:|---:|"]
        for (near, hold), number in self.numbers.items():
            out.append(f"| {'near ones alone' if near else 'every face'}, held {hold if isinstance(hold, str) else f'{hold} s'} | {number.ups / hours:.1f} | {number.downs / hours:.1f} | {100 * self.fewer[near, hold] / max(self.looked, 1e-9):.0f} |")
        out += ["", "| `world/events`, an hour | |", "|---|---:|"]
        out += [f"| {kind} | {self.events[kind] / hours:.1f} |" for kind in ("face_came", "face_gone", "arrived", "left")]
        return "\n".join(out)


def test():
    face = lambda tall=0.4: {"confidence": 0.9, "ymin": 0.1, "ymax": 0.1 + tall}
    hours = Hours()
    n = 0
    # Two at a desk for ten minutes, the head away for two seconds in every twenty; for a second a third one looks in; a small one walks by for four seconds.
    for tenth in range(0, 6000, 2):
        s = tenth / 10
        faces = [] if s % 20 < 2 else [face(), face()]
        if 100 <= s < 101:
            faces = faces + [face()]
        if 305 <= s < 309:
            faces = faces + [face(0.12)]
        hours.faces(1000 + s, {"faces": faces})
    by = lambda near, hold: (hours.numbers[near, hold].ups, hours.numbers[near, hold].downs, hours.numbers[near, hold].n)
    assert by(True, 2) == (1, 0, 2), by(True, 2)
    assert by(False, 2) == (2, 1, 2), by(False, 2)
    assert by(True, 0.5) == by(False, 5) == (1, 0, 2) or by(True, 0.5) == (1, 0, 2), by(True, 0.5)
    # One of them goes: two, till a minute after they were last seen together; then nobody.
    number = Number(2)
    seen = []
    for s in range(0, 300):
        number.look(s, 2 if s < 60 else 1 if s < 150 else 0)
        seen.append(number.n)
    assert (seen[1], seen[2], seen[118], seen[119], seen[208], seen[209]) == (0, 2, 2, 1, 1, 0), [seen[i] for i in (1, 2, 118, 119, 208, 209)]
    # Nobody watched in between: what was there before holds no more than a minute, and counts for no hold.
    number = Number(2)
    for s in (0, 1, 30, 31):
        number.look(s, 1)
    assert number.n == 0
    # Two sit there for half an hour; the second is in view for a second in every four. No unbroken two seconds ever: the number stands at one, and never moves.
    hours = Hours()
    for n in range(0, 1800 * 5):
        hours.faces(1000 + n / 5, {"faces": [face()] + [face()] * (n % 20 < 6)})
    blind, gathers = hours.numbers[True, 2], hours.numbers[True, f"2 s in all of {WITHIN:.0f}"]
    assert (blind.ups, blind.downs, blind.n) == (0, 0, 1) and hours.fewer[True, 2] > 0.99 * hours.looked, (blind.ups, blind.n, hours.fewer)
    assert gathers.n == 2 and gathers.downs == 0 and hours.fewer[True, f"2 s in all of {WITHIN:.0f}"] < 0.02 * hours.looked, (gathers.n, gathers.ups, hours.fewer)
    # Somebody alone who looks up for four seconds in every twenty, and is away for two minutes: none and one, by turns, and no change to a thought.
    number = Number(2)
    for n in range(0, 3000):
        number.look(n / 5, int(n % 100 < 20 and not 1000 < n < 1700))
    assert (number.ups, number.downs) == (0, 0), (number.ups, number.downs)
    # One look that shows a face too many is no second one by either.
    hours = Hours()
    for n in range(0, 300 * 5):
        hours.faces(1000 + n / 5, {"faces": [face()] + [face()] * (n % 150 == 0)})
    assert all(number.n == 1 for number in hours.numbers.values()), {way: number.n for way, number in hours.numbers.items()}
    print("ok")


def main():
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        return test()
    hours = Hours()
    read = collections.Counter()
    for topic, body, at in why_anew.read(paths, ("humans/faces/tracked", "world/events"), *span, when=True):
        read[topic] += 1
        if topic == "world/events":
            hours.events[body.get("kind")] += 1
        elif at:
            hours.faces(at / 1000, body)
    if not hours.last:
        sys.exit("NOTHING READ: no humans/faces/tracked in that stretch")
    print(hours.told())


if __name__ == "__main__":
    main()
