#!/usr/bin/env python3
"""Of the visits `visit_gap.py` finds within a gap: was it the same person who sat there meanwhile, or somebody else?

    who_meanwhile.py BUS*.jsonl.gz --day YYYY-MM-DD --from HH:MM --to HH:MM
    who_meanwhile.py --test

`old` goes, somebody is told in a new visit under the numbers `between`, then `new` comes, is told in that visit, and the eyes say it is `old`. A mend that lets the old visit go on takes `between` for them as well.
Near ones only. Three answers, by what the eyes say anywhere in that stretch of the very numbers, no chains:
**two people**: `unlike` names one of `between` beside `old` or `new`, or one of `between` is in a look together with `old` or `new`. **the same**: `again` ties one of `between` to `old` or `new`. Both, or neither: not said.
An `unlike` wants two prints of each, so a stranger who sat there without a word is mostly "not said". Beside each answer: how long `old` had been gone when `new` came, and whether one of `between` was near for 3 s and more, long enough for a print
that then matched nobody. **Bar, before any run: two people in at most 2 of the near ones of both days together.** Few isn't proof that the others were the same. Counts only.
"""
import collections
import sys

from by_the_eyes import NEAR
from visit_gap import BRIDGE, FACES, WORLD, Gaps
from why_anew import asked, read

LONG = ((120, "under 2 min"), (600, "2 to 10 min"), (float("inf"), "10 min and more"))
PRINTED_MS = 3000


class Meanwhile(Gaps):
    def __init__(self):
        self.told, self.lengths, self.now = collections.Counter(), collections.Counter(), {}
        super().__init__()

    def reset(self):
        super().reset()
        self.link, self.under, self.cases = {}, collections.defaultdict(set), []
        self.full = {}
        self.apart, self.tied = set(), set()
        self.beside, self.near_ms, self.last_at = set(), collections.Counter(), None

    def look(self, body, at):
        faces = {f["id"]: f["ymax"] - f["ymin"] for f in body.get("faces") or [] if f.get("id")}
        names = sorted(faces)
        self.beside.update(frozenset((a, b)) for n, a in enumerate(names) for b in names[n + 1:])
        # A hole in the record is no time in view.
        step = 0 if self.last_at is None else min(max(at - self.last_at, 0), 1000)
        self.last_at = at
        for name, tall in faces.items():
            if tall >= NEAR and name in self.last:
                self.near_ms[name] += step
        for name, others in (body.get("unlike") or {}).items():
            self.apart.update(frozenset((name, other)) for other in others)
        for name, old in (body.get("again") or {}).items():
            self.tied.add(frozenset((name, old)))
            self.link.setdefault(name, old)
        super().look(body, at)

    def classify(self, name, since):
        near, before = self.pending[name][0], self.count[BRIDGE, True]
        super().classify(name, since)
        if near and self.count[BRIDGE, True] > before:
            self.cases.append((name, self.link[name], self.now.get(name) or self.full.get(name)))

    def state(self, body):
        # The whole visit, not when it began: two who come in one look begin theirs together (Learn, 30 December).
        self.now = {}
        for person in body.get("people") or []:
            ids = (person.get("face") or {}).get("ids") or person.get("ids") or [person.get("track")]
            visible = self.visible.intersection(ids)
            if len(visible) == 1 and (visit := (person.get("visit") or {}).get("id")):
                self.now[next(iter(visible))] = visit
        super().state(body)
        self.full.update(self.now)
        for name, visit in self.now.items():
            self.under[visit].add(name)
        self.now = {}

    def finish(self):
        super().finish()
        for new, old, visit in self.cases:
            between = {one for one in self.under[visit] if one not in (new, old) and self.first[one] < self.first[new]}
            pairs = {frozenset((one, other)) for one in between for other in (old, new)}
            two, same = bool(pairs & (self.apart | self.beside)), bool(pairs & self.tied)
            who = "no number of it seen" if not between else "two people" if two and not same else "the same" if same and not two else "not said"
            gone = (self.first[new] - self.last[old][0]) / 1000
            long = next(word for most, word in LONG if gone < most)
            printed = any(self.near_ms[one] >= PRINTED_MS for one in between)
            self.told[who] += 1
            self.lengths[who, long, printed] += 1
        self.cases = []

    def show(self):
        self.finish()
        words = ("two people", "the same", "not said", "no number of it seen")
        print(f"World clock resets {self.resets}, near ones {sum(self.told.values())}\n")
        print("| who sat there meanwhile | near ones |\n|---|---:|")
        for word in words:
            print(f"| {word} | {self.told[word]} |")
        print("\n| | gone for | near for 3 s and more meanwhile | not |\n|---|---|---:|---:|")
        for word in words:
            for _, long in LONG:
                if self.lengths[word, long, True] + self.lengths[word, long, False]:
                    print(f"| {word} | {long} | {self.lengths[word, long, True]} | {self.lengths[word, long, False]} |")


def test():
    def play(until=93, tall=0.2, unlike=None, again=None, together=False, restart=False):
        """`a` goes at 19 s; `m` is told in a visit begun at 22 s until `until`; then `n` comes, told in it, and is `a`."""
        seen = Meanwhile()

        def moment(t, names, **eyes):
            seen.look({"faces": [{"id": name, "ymin": 0, "ymax": 0.2 if name != "m" else tall} for name in names], **eyes}, t * 1000)

        def state(t, name, since):
            person = {"face": {"ids": [name]}, "visit": {"id": f"visit-{int(since * 1e6)}-x"}}
            seen.state({"at_ms": int(t * 1000) + 1, "people": [person] if name else []})
        state(18, None, 0)
        for t in range(18, 20):
            moment(t, ["a"])
            state(t, "a", 1)
        for t in range(22, until):
            moment(t, ["m"], again=again)
            state(t, "m", 22)
        moment(until + 1, ["n"])
        state(until + 1, "n", 22)
        for t in range(until + 2, until + 4):
            moment(t, ["m", "n"] if together else ["n"], again={"n": "a"}, unlike=unlike)
            state(t, None if together else "n", 22)
        if restart:
            state(1, None, 0)
        seen.finish()
        assert sum(seen.told.values()) == 1, seen.told
        return next(iter(seen.lengths))
    def beside(x_from, tied):
        """`m` takes the seat at 22 s, `x` sits elsewhere from `x_from` on and stays beside `n`, who is `a` and told in the visit of `m`."""
        seen = Meanwhile()

        def second(t, names, **eyes):
            seen.look({"faces": [{"id": name, "ymin": 0, "ymax": 0.2} for name in names], **eyes}, t * 1000)
            start = {"a": 1, "m": 22, "n": 22, "x": x_from}
            seat = {"a": "a", "m": "m", "n": "m", "x": "x"}
            seen.state({"at_ms": t * 1000 + 1, "people": [{"face": {"ids": [name]}, "visit": {"id": f"visit-{int(start[name] * 1e6)}-{seat[name]}"}} for name in names]})
        for t in range(17, 20):
            second(t, ["a"])
        for t in range(22, 93):
            second(t, ["m", "x"] if t >= x_from else ["m"], again={"m": "a"} if tied else None)
        for t in range(94, 97):
            second(t, ["n", "x"], again={"n": "a"})
        seen.finish()
        assert sum(seen.told.values()) == 1, seen.told
        return next(iter(seen.lengths))[0]
    # Whoever comes in the same look as `m` is no part of the visit of `m`.
    assert beside(23, False) == beside(22, False) == "not said"
    assert beside(23, True) == beside(22, True) == "the same"
    assert play() == ("not said", "under 2 min", True)
    assert play(tall=0.02) == ("not said", "under 2 min", False)
    assert play(unlike={"n": ["m"]}) == ("two people", "under 2 min", True)
    assert play(unlike={"n": ["z"]})[0] == "not said"
    assert play(together=True, until=700) == ("two people", "10 min and more", True)
    assert play(again={"m": "a"})[0] == "the same"
    assert play(again={"m": "a"}, unlike={"n": ["m"]})[0] == "not said"
    assert play(until=400)[1] == "2 to 10 min"
    # What was seen before the lamp's clock began anew counts, by itself.
    assert play(unlike={"n": ["m"]}, restart=True)[0] == "two people"
    print("ok")


if __name__ == "__main__":
    testing, paths, span = asked(__doc__)
    if testing:
        test()
    else:
        seen, topics = Meanwhile(), set()
        for topic, body, at in read(paths, (FACES, WORLD), *span, when=True):
            topics.add(topic)
            if topic == WORLD:
                seen.state(body)
            else:
                seen.look(body, at)
        if topics != {FACES, WORLD}:
            sys.exit("Need both topics in the requested stretch.")
        seen.show()
