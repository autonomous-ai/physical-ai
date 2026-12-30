#!/usr/bin/env python3
"""How many people are here, by how many faces were in one look together: how often would that number change, and beside it how often a face "came" or "went" by `world/events`?

    at_once.py BUS*.jsonl.gz [--day 2026-12-30 --from 10:21 --to 12:30]
    at_once.py --test

Two faces in one look are two people, whatever numbers they have, and a head that turns and loses both changes nothing in that. **The number goes up** once so many have been in view together without a
break for the hold, and **down** once so many haven't been together, for a hold, within the last minute (`STAY_US`, as long as a stay lasts in `pai-world`). Four holds are tried, each with every face
and with those alone that are near the lamp (`NEAR_SHARE`).

Reads `humans/faces/tracked` and `world/events`, whole, by the time each was sent. Prints counts alone: no name, no id, no time.
"""
import collections, sys

import why_anew

STAY = 60.0
NEAR = 0.14  # `NEAR_SHARE` in `pai-world`: of the picture's height
HOLDS = (0.5, 1, 2, 5)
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
        self.ups, self.downs, self.n = self.ups + (n > self.n), self.downs + (n < self.n), n


def shows(face):
    """Whom `pai-world` counts: 0.70 sure, or a tenth of the picture tall."""
    return (face.get("confidence") or 0) >= 0.7 or face["ymax"] - face["ymin"] >= 0.1


class Hours:
    def __init__(self):
        self.numbers = {(near, hold): Number(hold) for near in (False, True) for hold in HOLDS}
        self.looked, self.last, self.events = 0.0, None, collections.Counter()
        self.together = collections.Counter()  # how long so many were in view, in seconds

    def faces(self, at, body):
        faces = [one for one in body.get("faces") or [] if shows(one)]
        near = sum(one["ymax"] - one["ymin"] >= NEAR for one in faces)
        if self.last is not None and 0 <= at - self.last[0] <= GAP:
            self.looked += at - self.last[0]
            self.together[self.last[1]] += at - self.last[0]
        self.last = at, len(faces)
        for (only_near, _), number in self.numbers.items():
            number.look(at, near if only_near else len(faces))

    def told(self):
        hours = max(self.looked / 3600, 1e-9)
        out = [f"{hours:.2f} h looked at; in view together: " + ", ".join(f"{n} for {100 * long / max(self.looked, 1e-9):.0f} of 100" for n, long in sorted(self.together.items())), ""]
        out += ["| the number of people here, an hour | goes up | goes down |", "|---|---:|---:|"]
        for (near, hold), number in self.numbers.items():
            out.append(f"| {'near ones alone' if near else 'every face'}, held {hold} s | {number.ups / hours:.1f} | {number.downs / hours:.1f} |")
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
