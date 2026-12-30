#!/usr/bin/env python3
"""A visit begins anew while somebody was lost (`why_anew.py`). Do the eyes know who it is, by their own prints? Had they said so before it began? And is the one seen last in
that direction (`where_they_sat.py`, the second guess) the one they name?

    by_the_eyes.py BUS*.jsonl.gz [--day 2026-12-30 --from 10:21 --to 12:30]
    by_the_eyes.py --test

The witness is `humans/faces/tracked`: `again` says a passing id was here under another one, `unlike` that it is somebody else than those. It knows no names, and a print may err.
What the eyes said at any time of the stretch counts, also long after the visit began; a passing id that was away for over a minute is taken for a new one.
Match against the ids seen before the visit began. Judge the first later reassignment of its visible id against the lost visit the eyes linked it to.
If several visits match, the eyes alone cannot tell which one was right.
One wrong `again` ties two people into one chain, and from then on every `unlike` between them speaks against everybody in it. So of such a chain only what was said
of this very id counts: it was one of the lost ones' ids, or it is somebody else than that one.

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
    "knot": "one of the lost, but only by a chain in which two are told to be different",
    "other": "somebody else than all of those just lost",
    "some": "somebody else than some of the lost; the others are open",
    "nothing": "nothing of it",
}


class ByTheEyes(where_they_sat.Sat):
    def __init__(self):
        super().__init__()
        self.tall, self.turn, self.seen_at = {}, collections.Counter(), {}  # an id -> how tall it is in this look; the how manieth it is under that name; when it was seen
        self.up, self.unlike, self.linked = {}, set(), set()  # an id -> the one it was before; two that are two people; two that `again` named as one, each time it did
        self.under, self.met, self.early = collections.defaultdict(set), {}, {}
        self.waiting, self.destination = {}, {}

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
            self.linked.add((self.key(name), self.key(before)))
            a, b = self.top(self.key(name)), self.top(self.key(before))
            if a != b:
                self.up[a] = b
        for name, others in (body.get("unlike") or {}).items():
            self.unlike |= {(self.key(name), self.key(other)) for other in others}

    def take(self, world):
        at, was = int(world.get("at_ms") or 0) * 1000, len(self.born)
        people = {(one.get("visit") or {}).get("id"): one for one in world.get("people") or []}
        people.pop(None, None)
        super().take(world)
        # Use the face in this look. A track can be a guess, with aliases
        # from earlier looks that belong to other people.
        visible = {}
        for v, one in people.items():
            ids = (one.get("face") or {}).get("ids") or one.get("ids") or [one.get("track")]
            here = [i for i in ids if i in self.tall]
            if len(here) == 1:
                visible[v] = here[0]
        # Freeze the evidence before adding this look. A later reassignment
        # by World must never supply the eyes' own evidence for that match.
        for visit, way, _ in self.born[was:]:
            if way not in TWO or visit not in visible:
                continue
            name = visible[visit]
            mine = self.key(name)
            lost = {v: frozenset(self.under[v]) for v, t in self.last_seen.items() if v not in people and 0 <= at - t < STAY}
            self.early[visit] = set().union(*self.under.values())
            self.met[visit] = mine, self.tall[name], lost, self.matches(mine, lost)
        for v, name in visible.items():
            key = self.key(name)
            self.under[v].add(key)
            previous = self.waiting.get(key)
            if previous is not None and previous != v:
                self.destination.setdefault(previous, v)
                del self.waiting[key]
            if v in self.met and self.met[v][0] == key and v not in self.destination:
                self.waiting[key] = v

    def matches(self, mine, lost):
        """Two distinct passing ids must be linked by the eyes themselves."""
        me = self.top(mine)
        return [v for v, ids in lost.items() if any(one != mine and self.top(one) == me for one in ids)]

    def who(self, visit):
        """What the eyes say of whoever began this visit, and which of the lost ones' visits it is."""
        mine, _, lost, _ = self.met[visit]
        me = self.top(mine)
        same = self.matches(mine, lost)
        if same:
            if frozenset((me,)) not in self.apart:
                return "lost", same
            # Two in this chain are told to be different, maybe two others. What was said of this very id decides, each lost visit by itself.
            named = [v for v in same if any((mine, one) in self.linked for one in lost[v])]
            denied = {v for v in same if any((mine, one) in self.unlike or (one, mine) in self.unlike for one in lost[v])}
            if left := [v for v in named if v not in denied]:
                return "lost", left
            return ("both", named) if named else ("knot", [])
        apart = [v for v, ids in lost.items() if any(frozenset((me, self.top(one))) in self.apart for one in ids)]
        if any(one != mine and self.top(one) == me for one in self.early[visit]):
            return "before", []
        return ("other" if lost and len(apart) == len(lost) else "some" if apart else "nothing"), []

    def says(self):
        self.apart = {frozenset((self.top(a), self.top(b))) for a, b in self.unlike}
        eligible = [visit for visit, way, _ in self.born if way in TWO]
        born = [visit for visit in eligible if visit in self.met]
        ways = {visit: way for visit, way, _ in self.born}
        word = {visit: self.who(visit) for visit in born}
        near = {visit: self.met[visit][1] >= NEAR for visit in born}
        table = collections.Counter((word[v][0], ways[v], near[v]) for v in born)
        out = [f"{len(eligible)} visits begun anew with somebody lost, {len(eligible) - len(born)} without a unique visible id",
               f"{len(born)} checked, {sum(near.values())} of them by a face near the lamp", ""]
        out += ["| by their prints it is | " + " | ".join(f"{way}, near | far" for way in TWO) + " | all, near | far |", "|---|" + "---:|" * 8]
        for what, says in SAYS.items():
            row = [table[what, way, close] for way in TWO for close in (True, False)]
            out.append(f"| {says} | " + " | ".join(map(str, row)) + f" | {sum(row[::2])} | {sum(row[1::2])} |")
        when = collections.Counter()
        for v, (what, same) in word.items():
            if what != "lost":
                continue
            if len(same) > 1:
                result = "several"
            elif v not in self.destination:
                result = "none"
            else:
                result = "right" if self.destination[v] in same else "different"
            when[bool(set(self.met[v][3]) & set(same)), result, near[v]] += 1
        out += ["", "| the eyes know them as one of the lost | near | far |", "|---|---:|---:|"]
        for knew, says in ((True, "had said so before the visit began"), (False, "said so only later")):
            for mended, then in (("right", "the lamp put it right later"), ("different", "the lamp went to a different visit"),
                                 ("none", "no reassignment seen"), ("several", "several lost visits match")):
                out.append(f"| {says}; {then} | {when[knew, mended, True]} | {when[knew, mended, False]} |")
        guess = collections.Counter()
        for v in born:
            who, there = self.newest.get(v, (None, 0))
            what, same = word[v]
            if who is None or what in ("both", "knot") or len(same) > 1:
                continue
            apart = any(frozenset((self.top(self.met[v][0]), self.top(one))) in self.apart for one in self.met[v][2].get(who, ()))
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
    assert row(told, "had said so before the visit began; no reassignment seen") == ["1", "1"], told
    assert row(told, "is them") == ["2", "0", "0"] and "**2 right, 0 wrong**: under 20" in told, told
    # They say so two seconds later, and the lamp puts c under a's visit.
    told = play((0, {}, a, b), (3, {}), (5, {}, c, d), (7, {"again": {"c": "a"}}, ("a", o, 0.3, 0.3, "c"), d))
    assert row(told, "said so only later; the lamp put it right later") == ["1", "0"], told
    assert row(told, SAYS["nothing"])[-2:] == ["0", "1"], told
    # World can assign c to a visit even when the eyes never made a match.
    # Only a match to the visit actually taken over supports the correction.
    for early, late, when in (({}, {}, None), ({"again": {"c": "a"}}, {}, "had said so before the visit began"),
                              ({}, {"again": {"c": "a"}}, "said so only later")):
        for target in ("a", "b"):
            told = play((0, {}, a, b), (3, {}), (5, early, c), (7, late, (target, o, 0.3, 0.3, "c")))
            if when is None:
                assert row(told, SAYS["nothing"])[-2:] == ["1", "0"], told
            else:
                result = "the lamp put it right later" if target == "a" else "the lamp went to a different visit"
                assert row(told, f"{when}; {result}") == ["1", "0"], told
    # c is first linked to a face outside the lost pair. Only the later
    # link from that face to a establishes which lost visit to check.
    told = play((0, {}, a, b), (3, {}), (5, {"again": {"c": "e"}}, c),
                (7, {"again": {"e": "a"}}, ("a", o, 0.3, 0.3, "c")))
    assert row(told, "said so only later; the lamp put it right later") == ["1", "0"], told
    told = play((0, {}, a, b), (3, {}), (5, {"again": {"c": "a", "b": "a"}}, c))
    assert row(told, "had said so before the visit began; several lost visits match") == ["1", "0"], told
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
    # In the morning the eyes took y for x, and said later that they are two. c is a, by its own print: that x and y are two says nothing against it.
    x, y = ("x", o, 0.3, 0.3, "x"), ("y", o + 2, 0.7, 0.3, "y")
    knot = (0, {}, x), (2, {"again": {"y": "x"}}, x, y), (3, {"unlike": {"y": ["x"]}}, x, y), (4, {"again": {"a": "x"}}, ("x", o, 0.3, 0.3, "a"), y)
    told = play(*knot, (6, {}), (8, {"again": {"c": "a"}}, ("c", o + 8, 0.3, 0.3, "c")))
    assert row(told, SAYS["lost"])[-2:] == ["1", "0"] and row(told, SAYS["both"])[-2:] == ["0", "0"], told
    assert row(told, "had said so before the visit began; no reassignment seen") == ["1", "0"], told
    # And told to be somebody else than y: that fits, as it's a (Learn, 30 December). Only told to be a and not a, they contradict themselves.
    for other, says in (("y", "lost"), ("a", "both")):
        told = play(*knot, (6, {}), (8, {"again": {"c": "a"}, "unlike": {"c": [other]}}, ("c", o + 8, 0.3, 0.3, "c")))
        assert row(told, SAYS[says])[-2:] == ["1", "0"], (other, told)
    # Named as an id that is none of theirs, c is tied to them by that chain alone, which can't say to whom.
    told = play(*knot, (6, {}), (8, {"again": {"c": "z", "z": "a"}}, ("c", o + 8, 0.3, 0.3, "c")))
    assert row(told, SAYS["knot"])[-2:] == ["1", "0"] and row(told, SAYS["lost"])[-2:] == ["0", "0"], told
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
