#!/usr/bin/env python3
"""When a visit returns as another ends, is the old passing id visible again?

    python3 return_box.py --day 2026-12-30 --from 10:21 --to 12:30 BUS...
    python3 return_box.py --test

Same cohort and topics as gap_before.py. At each relevant world view intersect
the visit's ids and its own face's ids with the most recent tracked picture.
Require exactly one common id. This is an alignment by bus order. A silent
or out-of-order picture can leave it unresolved.

For single returns, compare the box at the last old view to the first and
all recorded boxes of the incoming id from the new view until the swap.
IoU is in the picture alone. The eyes also compensate for camera movement.
No picture, position, time of day or id is printed. No proof of identity.
"""
import collections
import statistics
import sys
from pathlib import Path

if sys.flags.isolated:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import gap_before
import why_anew

OVERLAP = 0.2  # SAME_OVERLAP in eyes/src/bus_out.rs, before any head compensation here


def iou(a, b):
    left, top, right, bottom = a
    x, y, end, base = b
    area = (right - left) * (bottom - top) + (end - x) * (base - y)
    shared = max(0, min(right, end) - max(left, x)) * max(0, min(bottom, base) - max(top, y))
    return shared / (area - shared)


def visible(person, frame):
    own = (person.get("face") or {}).get("ids") or []
    common = frame.keys() & gap_before.aliases(person) & set(own)
    return next(iter(common)) if len(common) == 1 else None


class Boxes(gap_before.Gaps):
    def __init__(self):
        super().__init__()
        self.frames = [{}]
        self.last_box = {}
        self.gone = {}
        self.returned = {}
        self.first_box = {}

    def faces(self, at, body):
        super().faces(at, body)
        frame = {}
        for face in body.get("faces") or []:
            box = tuple(face[k] for k in ("xmin", "ymin", "xmax", "ymax"))
            if box[0] < box[2] and box[1] < box[3]:
                frame[face["id"]] = box
        self.frames.append(frame)

    def take(self, world):
        if not world.get("at_ms"):
            return
        index = len(self.frames) - 1
        now = {(p.get("visit") or {}).get("id"): visible(p, self.frames[index]) for p in world.get("people") or []}
        now.pop(None, None)
        for back in now.keys() - self.look:
            for out in self.look - now.keys():
                self.returned.setdefault((out, back), (index, now[back]))
        n = len(self.born)
        super().take(world)
        for new, _, lost in self.born[n:]:
            self.first_box[new] = index, now[new]
            self.gone[new] = {v: self.last_box[v] for v in lost}
        for visit, key in now.items():
            self.last_box[visit] = index, key

    def windows(self):
        for visit, _, lost in self.born:
            if self.came_of(visit, lost) != "joined":
                continue
            key, previous = self.start[visit]
            swaps = {old: self.transfers[visit, old] for old in lost if (visit, old) in self.transfers}
            when = min(time for time, _ in swaps.values())
            back = [old for old, (t, _) in swaps.items() if t == when]
            if sum(key in swaps[v][1] for v in back) == 1:
                yield "carried", None, None
                continue
            if len(back) != 1:
                yield "multiple", None, None
                continue
            old = back[0]
            before, first = self.gone[visit][old]
            start, new = self.first_box[visit]
            stop, returned = self.returned[visit, old]
            if returned is None:
                label = "unresolved"
            elif returned == first:
                label = "same last id"
            elif returned in previous[old]:
                label = "another previous id"
            else:
                label = "different id"
            if not first or not new or first == new or not before < start < stop:
                yield label, None, None
                continue
            # The previous and incoming boxes can both be visible. Count
            # this explicitly instead of inferring a disappearance.
            together = any(first in f and new in f for f in self.frames[before:stop + 1])
            indices = [i for i in range(start, stop) if new in self.frames[i]]
            yield label, together, (before, first, indices, new)

    def cases(self):
        for label, together, window in self.windows():
            if window is None:
                yield label, together, []
                continue
            before, first, indices, new = window
            prior = self.frames[before][first]
            yield label, together, [iou(prior, self.frames[i][new]) for i in indices]


def report(count):
    cases = list(count.cases())
    totals = collections.Counter(label for label, *_ in cases)
    single = [row for row in cases if row[0] not in ("multiple", "carried")]
    out = [f"{count.visits} visits, {len(count.born)} begun anew, {len(cases)} joined.",
           f"Unique carry {totals['carried']}. Remaining swaps with multiple returns {totals['multiple']}, one return {len(single)}.",
           "", "single return | all | paired boxes | ever together | first IoU ≥ 0.2 | median IoU ≥ 0.2 | never touch",
           "---|---:|---:|---:|---:|---:|---:"]
    for name in ("same last id", "another previous id", "different id", "unresolved", "all"):
        rows = [(both, values) for label, both, values in single if name == "all" or name == label]
        fits = [values for _, values in rows if values]
        sums = [len(rows), len(fits), sum(bool(both) for both, _ in rows),
                sum(x[0] >= OVERLAP for x in fits), sum(statistics.median(x) >= OVERLAP for x in fits),
                sum(max(x) == 0 for x in fits)]
        out.append(name + " | " + " | ".join(map(str, sums)))
    return "\n".join(out)


def test():
    def play(returning="a", shift=0, beside=False, two=False, carried=False):
        count = Boxes()
        def look(t, boxes, *visits):
            count.faces(t, {"faces": [{"id": key, "xmin": x, "xmax": x+.1, "ymin": .1, "ymax": .3}
                                      for key, x in boxes.items()]})
            count.take({"at_ms": t+1, "people": [
                {"track": name, "visit": {"id": name}, "ids": ids, "face": {"ids": ids}} for name, ids in visits]})
        others = [("other", ["b"])] if two else []
        look(1000, {"a": .1, "b": .7}, ("old", ["a", "prior"]), *others)
        look(1200, {})
        look(1500, {"n": .1+shift}, ("new", ["n"]))
        count.faces(1700, {"faces": [{"id": "n", "xmin": .7, "xmax": .8, "ymin": .1, "ymax": .3}]})
        back = {returning: .1, "b": .7} if returning else {}
        if beside:
            back["n"] = .6
        look(2000, back, ("old", ["a", "prior", returning, *(["n"] if carried else [])]), *others)
        return list(count.cases())[0], report(count)

    assert play()[0] == ("same last id", False, [1.0, 0.0])
    assert play("prior")[0][0] == "another previous id"
    assert play("c")[0][0] == "different id"
    assert play(None)[0][0] == "unresolved"
    assert "same last id | 1 | 1 | 1 | 0 | 0 | 1" in play(shift=.4, beside=True)[1]
    assert play(two=True)[0][0] == "multiple"
    assert play(carried=True)[0][0] == "carried"
    assert visible({"ids": ["a", "b"], "track": "a", "face": {"ids": ["a", "b"]}}, {"a": (), "b": ()}) is None
    print("ok")


if __name__ == "__main__":
    testing, paths, window = why_anew.asked(__doc__)
    if testing:
        test()
    else:
        stream = why_anew.read(paths, (gap_before.WORLD, gap_before.FACES), *window, timed=True)
        count = Boxes()
        for at, topic, body in stream:
            if topic == gap_before.FACES:
                count.faces(at, body)
            else:
                count.take(body)
        if not count.at or not count.pictures:
            sys.exit("Need world/state and populated humans/faces/tracked in this stretch.")
        print(report(count))
