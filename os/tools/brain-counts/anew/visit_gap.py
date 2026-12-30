#!/usr/bin/env python3
"""Column (a): can the visit already shown bridge a gap between two face ids?

    visit_gap.py BUS*.jsonl.gz --day YYYY-MM-DD --from HH:MM --to HH:MM
    visit_gap.py --test

One case per new passing id on its first direct 'again'. Count near and far
at that look separately. Compare the last look at the old id with the first
look at the new id, not the possibly much later reading of the print.
Use only the visit actually published for that face just before the link,
or the first one seen afterwards if there was none. An intermediate guess
made and replaced within one look is invisible. This is evidence for the
shape of a gap, not proof of which branch of the program ran.

Read humans/faces/tracked and world/state. Print counts only.
"""
import collections
import sys

from by_the_eyes import NEAR
from why_anew import STAY, asked, read

FACES, WORLD = "humans/faces/tracked", "world/state"
BRIDGE = "visit began within the gap"
UNKNOWN = "missing or ambiguous visit"


class Gaps:
    def __init__(self):
        self.count = collections.Counter()
        self.resets = 0
        self.reset()

    def reset(self):
        self.world = None
        self.first, self.last, self.visit = {}, {}, {}
        self.visible, self.since_world = set(), set()
        self.linked, self.pending = set(), {}

    def finish(self):
        for near, *_ in self.pending.values():
            self.count[UNKNOWN, near] += 1
        self.pending.clear()

    def look(self, body, at):
        faces = {f["id"]: f["ymax"] - f["ymin"] for f in body.get("faces") or [] if f.get("id")}
        self.visible = set(faces)
        for name in self.pending.keys() - self.visible:
            self.classify(name, None)
        for name in faces:
            self.first.setdefault(name, at)
            # A compact recording has only wall time on the look. Bound
            # its time on the visit clock by the world rows on either side.
            self.last[name] = at, self.world, None
            self.since_world.add(name)
        for name, old in (body.get("again") or {}).items():
            if name not in faces or name in self.linked:
                continue
            self.linked.add(name)
            near = faces[name] >= NEAR
            if old not in self.last:
                self.count["old id outside recording", near] += 1
                continue
            seen, low, high = self.last[old]
            gap = self.first[name] - seen
            if gap <= 0:
                self.count["id lifetimes overlap or tie", near] += 1
            elif gap * 1000 <= STAY:
                self.count["gap at most one minute", near] += 1
            elif low is None or high is None:
                self.count["old look not bracketed", near] += 1
            else:
                self.pending[name] = near, low, high
                if name in self.visit:
                    self.classify(name, self.visit[name])

    def classify(self, name, since):
        near, low, high = self.pending.pop(name)
        if since is None:
            reason = UNKNOWN
        elif since <= low:
            reason = "visit already under way beside old id"
        elif since >= high + STAY:
            reason = "visit began a minute or more later"
        elif high < since < low + STAY:
            reason = BRIDGE
        else:
            reason = "clock bounds straddle cutoff"
        self.count[reason, near] += 1

    def state(self, body):
        now = int(body["at_ms"]) * 1000
        if self.world is not None and now < self.world:
            self.finish()
            self.reset()
            self.resets += 1
        self.world = now
        for name in self.since_world:
            at, low, _ = self.last[name]
            self.last[name] = at, low, now + 999
        self.since_world.clear()
        seen = collections.defaultdict(list)
        for person in body.get("people") or []:
            ids = (person.get("face") or {}).get("ids") or person.get("ids") or [person.get("track")]
            visible = self.visible.intersection(ids)
            if len(visible) != 1:
                continue
            visit = (person.get("visit") or {}).get("id", "").split("-", 2)
            since = int(visit[1]) if len(visit) == 3 and visit[0] == "visit" and visit[1].isdigit() else None
            seen[next(iter(visible))].append(since)
        for name, starts in seen.items():
            since = starts[0] if len(starts) == 1 else None
            if name in self.pending:
                self.classify(name, since)
            self.visit[name] = since

    def show(self):
        self.finish()
        print("World clock resets", self.resets)
        print("| first direct link per new id | near | far |\n|---|---:|---:|")
        for row in sorted({BRIDGE, *(kind for kind, _ in self.count)}):
            print(f"| {row} | {self.count[row, True]} | {self.count[row, False]} |")
        print("All direct links", sum(self.count.values()))


def test():
    def play(start, came=74, height=0.2, early=False, restart=False):
        gaps = Gaps()
        def look(t, name, again=None):
            face = dict(id=name, ymin=0, ymax=height)
            gaps.look(dict(faces=[face], again=again), t * 1000)
        def state(t, name=None):
            person = dict(face=dict(ids=[name]), visit=dict(id=f"visit-{int(start * 1e6)}-middle"))
            gaps.state(dict(at_ms=int(t * 1000), people=[person] if name else []))
        state(18.9)
        look(19, "old")
        state(19.1)
        if restart:
            state(1)
        look(19 + came, "new")
        if early:
            state(19 + came, "new")
        for t in (100, 101):
            look(t, "new", {"new": "old"})
            state(t, "new" if start else None)
        gaps.finish()
        assert sum(gaps.count.values()) == 1
        return next(iter(gaps.count))
    assert play(22) == (BRIDGE, True)
    assert play(22, early=True, height=0.05) == (BRIDGE, False)
    assert play(22, came=60)[0] == "gap at most one minute"
    assert play(80)[0] == "visit began a minute or more later"
    assert play(19)[0] == play(79)[0] == "clock bounds straddle cutoff"
    assert play(18)[0] == "visit already under way beside old id"
    assert play(0)[0] == UNKNOWN
    assert play(22, restart=True)[0] == "old id outside recording"
    print("ok")


if __name__ == "__main__":
    testing, paths, span = asked(__doc__)
    if testing:
        test()
    else:
        gaps = Gaps()
        topics = set()
        for topic, body, at in read(paths, (FACES, WORLD), *span, when=True):
            topics.add(topic)
            if topic == WORLD:
                gaps.state(body)
            else:
                gaps.look(body, at)
        if topics != {FACES, WORLD}:
            sys.exit("Need both topics in the requested stretch.")
        gaps.show()
