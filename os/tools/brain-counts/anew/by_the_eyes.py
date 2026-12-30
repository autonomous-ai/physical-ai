#!/usr/bin/env python3
"""A visit begins anew while somebody was lost (`why_anew.py`). Do the eyes know who it is, by their own prints? Had they said so before it began? And is the one seen last in
that direction (`where_they_sat.py`, the second guess) the one they name?

    by_the_eyes.py BUS*.jsonl.gz [--day 2026-12-30 --from 10:21 --to 12:30]
    by_the_eyes.py --test

The witness is `humans/faces/tracked`: `again` says a passing id was here under another one, `unlike` that it is somebody else than those. It knows no names, and a print may err.
What the eyes said at any time of the stretch counts, also long after the visit began; a passing id that was away for over a minute is taken for a new one.

Reads what `where_they_sat.py` reads. Prints counts alone: no name, no id, no place.
"""
import collections, sys

import where_they_sat
import why_anew
from why_anew import STAY

NEAR = 0.1  # `pai_msgs::SOMEONE_TALL`, in heights of the picture
TWO = ("two new", "two lost", "one for one")
SAYS = {
    "lost": "one of those just lost",
    "before": "somebody from before, not one of those just lost",
    "both": "one of the lost, and somebody else than that one: they contradict themselves",
    "other": "somebody else than all of those just lost",
    "some": "somebody else than some of the lost; the others are open",
    "nothing": "nothing of it",
}


class ByTheEyes(where_they_sat.Sat):
    def __init__(self):
        super().__init__()
        self.tall, self.turn, self.seen_at = {}, collections.Counter(), {}  # an id -> how tall it is in this look; the how manieth it is under that name; when it was seen
        self.up, self.unlike, self.said = {}, set(), set()  # an id -> the one it was before; two that are two people; ids of which `again` was said
        self.under, self.met = collections.defaultdict(set), {}  # a visit -> the ids it was seen under; a visit begun anew -> its id, how tall, whom it may have been, whether `again` was said

    def key(self, name):
        return name, self.turn[name]

    def top(self, one):
        while one in self.up:
            one = self.up[one]
        return one

    def faces(self, body):
        super().faces(body)
        at = self.at or 0
        self.tall = {}
        for face in body.get("faces") or []:
            name = face["id"]
            if at - self.seen_at.get(name, at) > STAY:
                self.turn[name] += 1
            self.seen_at[name] = at
            self.tall[name] = face.get("ymax", 0) - face.get("ymin", 0)
        for name, before in (body.get("again") or {}).items():
            self.said.add(self.key(name))
            a, b = self.top(self.key(name)), self.top(self.key(before))
            if a != b:
                self.up[a] = b
        for name, others in (body.get("unlike") or {}).items():
            self.unlike |= {(self.key(name), self.key(other)) for other in others}

    def take(self, world):
        at, was = int(world.get("at_ms") or 0) * 1000, len(self.born)
        people = {(one.get("visit") or {}).get("id"): one for one in world.get("people") or []}
        people.pop(None, None)
        lost = [v for v, t in self.last.items() if v not in people and at - t < STAY]
        super().take(world)
        for visit, one in people.items():
            self.under[visit] |= {self.key(i) for i in {one.get("track"), *(one.get("ids") or [])} if i in self.tall}
        for visit, *_ in self.born[was:]:
            name = people[visit].get("track")
            self.met[visit] = self.key(name), self.tall.get(name, 0), lost, self.key(name) in self.said

    def who(self, visit):
        """What the eyes say of whoever began this visit, and which of the lost ones' visits it is."""
        mine, _, lost, _ = self.met[visit]
        me = self.top(mine)
        same = [v for v in lost if any(self.top(one) == me for one in self.under[v])]
        apart = [v for v in lost if self.under[v] and any(frozenset((me, self.top(one))) in self.apart for one in self.under[v])]
        if same:
            return ("both" if set(same) & set(apart) else "lost"), same
        if any(self.top(one) == me for one in self.early[visit]):
            return "before", []
        return ("other" if len(apart) == len(lost) else "some" if apart else "nothing"), []

    def says(self):
        self.apart = {frozenset((self.top(a), self.top(b))) for a, b in self.unlike}
        born = [visit for visit, way, _ in self.born if way in TWO and visit in self.met]
        ways = {visit: way for visit, way, _ in self.born}
        order = {visit: n for n, visit in enumerate(self.first)}
        self.early = {visit: {one for v, ones in self.under.items() if order[v] < order[visit] for one in ones} for visit in born}
        word = {visit: self.who(visit) for visit in born}
        near = {visit: self.met[visit][1] >= NEAR for visit in born}
        table = collections.Counter((word[v][0], ways[v], near[v]) for v in born)
        out = [f"{len(born)} visits begun anew with somebody lost; {sum(near.values())} of them by a face near the lamp", ""]
        out += ["| by their prints it is | " + " | ".join(f"{way}, near | far" for way in TWO) + " | all, near | far |", "|---|" + "---:|" * 8]
        for what, says in SAYS.items():
            row = [table[what, way, close] for way in TWO for close in (True, False)]
            out.append(f"| {says} | " + " | ".join(map(str, row)) + f" | {sum(row[::2])} | {sum(row[1::2])} |")
        when = collections.Counter((self.met[v][3], v in self.was, near[v]) for v in born if word[v][0] == "lost")
        out += ["", "| the eyes know them as one of the lost | near | far |", "|---|---:|---:|"]
        for knew, says in ((True, "had said so before the visit began"), (False, "said so only later")):
            for mended, then in ((True, "the lamp put it right later"), (False, "the lamp never did")):
                out.append(f"| {says}; {then} | {when[knew, mended, True]} | {when[knew, mended, False]} |")
        guess = collections.Counter()
        for v in born:
            who, there = self.newest.get(v, (None, 0))
            what, same = word[v]
            if who is None or what == "both":
                continue
            apart = any(frozenset((self.top(self.met[v][0]), self.top(one))) in self.apart for one in self.under[who])
            guess["right" if who in same else "another" if same else "other" if apart else "open", min(there, 3)] += 1
        out += ["", "| the one seen last in that direction, by the eyes | one was there | two | three and more |", "|---|---:|---:|---:|"]
        for what, says in (("right", "is them"), ("another", "isn't: it's another of the lost"), ("other", "isn't: it's somebody else"), ("open", "nobody can say")):
            out.append(f"| {says} | " + " | ".join(str(guess[what, n]) for n in (1, 2, 3)) + " |")
        good, bad = (sum(guess[what, n] for what in whats for n in (1, 2, 3)) for whats in (("right",), ("another", "other")))
        out.append(f"\n**{good} right, {bad} wrong**" + ("" if good + bad >= 20 else ": under 20, too few to go by"))
        return "\n".join(out)


def test():
    def play(*looks):
        """Each look: second, what the eyes say (`again`, `unlike`), then (visit's track, since when, where in the picture, how tall, the id it is seen under)."""
        eyes = ByTheEyes()
        for second, says, *people in looks:
            at = 1_000_000_000 + int(second * 1e6)
            eyes.at = at - 1000  # the eyes speak just before the world
            eyes.joints({"name": ["base_yaw"], "position": [0.0]})
            eyes.faces({"faces": [{"id": i, "xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.0, "ymax": tall} for _, _, x, tall, i in people], **says})
            eyes.take({"at_ms": at // 1000, "people": [{"track": t, "ids": sorted({t, i}), "visit": {"id": f"visit-{int(s * 1e6)}-{t}"}} for t, s, _, _, i in people]})
        return eyes.says()

    def row(told, name):
        return next([cell.strip() for cell in line.split("|")[2:-1]] for line in told.split("\n") if line.startswith(f"| {name}"))

    o = 1000
    a, b = ("a", o, 0.3, 0.3, "a"), ("b", o, 0.7, 0.05, "b")
    c, d = ("c", o + 5, 0.3, 0.3, "c"), ("d", o + 5, 0.7, 0.05, "d")
    # Two are lost and two come. The eyes know both at once, c the near one and d the far one, and the lamp goes on with neither.
    told = play((0, {}, a, b), (3, {}), (5, {"again": {"c": "a", "d": "b"}}, c, d), (80, {}, c, d))
    assert row(told, SAYS["lost"]) == ["1", "1", "0", "0", "0", "0", "1", "1"], told
    assert row(told, "had said so before the visit began; the lamp never did") == ["1", "1"], told
    assert row(told, "is them") == ["2", "0", "0"] and "**2 right, 0 wrong**: under 20" in told, told
    # They say so two seconds later, and the lamp puts c under a's visit.
    told = play((0, {}, a, b), (3, {}), (5, {}, c, d), (7, {"again": {"c": "a"}}, ("a", o, 0.3, 0.3, "c"), d))
    assert row(told, "said so only later; the lamp put it right later") == ["1", "0"], told
    assert row(told, SAYS["nothing"])[-2:] == ["0", "1"], told
    # They changed places: c sits where a sat, and is b.
    told = play((0, {}, a, b), (3, {}), (5, {"again": {"c": "b"}}, c, d))
    assert row(told, "isn't: it's another of the lost") == ["1", "0", "0"], told
    # Somebody else than both; somebody else than one, which leaves the other open.
    told = play((0, {}, a, b), (3, {}), (5, {"unlike": {"c": ["a", "b"], "d": ["a"]}}, c, d))
    assert row(told, SAYS["other"])[-2:] == ["1", "0"] and row(told, SAYS["some"])[-2:] == ["0", "1"], told
    assert row(told, "isn't: it's somebody else") == ["1", "0", "0"] and row(told, "nobody can say") == ["1", "0", "0"], told
    # Both `again` and `unlike` for the same two.
    told = play((0, {}, a, b), (3, {}), (5, {"again": {"c": "a"}, "unlike": {"c": ["a"]}}, c, d))
    assert row(told, SAYS["both"])[-2:] == ["1", "0"], told
    # By a chain: a was e before, and c is known as e.
    e = ("e", o, 0.3, 0.3, "e")
    told = play((0, {}, e, b), (1, {"again": {"a": "e"}}, ("e", o, 0.3, 0.3, "a"), b), (3, {}), (5, {"again": {"c": "e"}}, c, d))
    assert row(told, SAYS["lost"])[-2:] == ["1", "0"], told
    # Known from over a minute ago, while the one just lost is somebody else.
    told = play((0, {}, a), (90, {}, ("b", o + 90, 0.7, 0.3, "b")), (93, {}), (95, {"again": {"c": "a"}}, ("c", o + 95, 0.7, 0.3, "c")))
    assert row(told, SAYS["before"])[-2:] == ["1", "0"], told
    print("ok")


def main():
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        return test()
    eyes = ByTheEyes()
    takes = {"world/state": eyes.take, "humans/faces/tracked": eyes.faces, "body/now": eyes.body, "body/joint_states": eyes.joints}
    read = collections.Counter()
    for topic, body in why_anew.read(paths, tuple(takes), *span):
        read[topic] += 1
        takes[topic](body)
    if missing := [topic for topic in takes if not read[topic]]:
        sys.exit(f"NOTHING READ of {', '.join(missing)}")
    print(eyes.says())


if __name__ == "__main__":
    main()
