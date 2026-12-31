#!/usr/bin/env python3
"""What did the eyes say when a visit later joined another one?

    python3 gap_before.py --day 2026-12-30 --from 10:21 --to 12:30 BUS...
    python3 gap_before.py --test

Use the exact world/state window and 'joined' cohort of why_anew. A join is
a visit disappearing as a previous one returns. That alone does not prove
identity. Match by the passing id carried into the returning visit. Keep
ambiguous cases in the total. Read humans/faces/tracked in the same files.

Time the gap from the last picture of the previous visit to the first of
the new id (bus milliseconds less age_ms). Check both links on that first
look and cumulatively through two seconds. The tracker retains a box at
exactly 1500 ms, so show equality separately. No names, ids or times of day
in the output. A gap in the recording may lengthen the apparent absence.
"""
import collections
import sys
from pathlib import Path

if sys.flags.isolated:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import why_anew

FACES = "humans/faces/tracked"
WORLD = "world/state"
KEEP = 1500  # ms, SAME_WITHIN_US in crates/eyes/src/bus_out.rs
WINDOW = 2000  # ms, requested follow-up
BANDS = ("below", "equal", "above", "unknown")


def aliases(person):
    return set(person.get("ids") or []) | {person["track"]}


def band(ms):
    if ms is None:
        return "unknown"
    return "below" if ms < KEEP else "above" if ms > KEEP else "equal"


class Gaps(why_anew.Count):
    def __init__(self):
        super().__init__()
        self.pictures = collections.defaultdict(list)
        self.latest = {}
        self.start = {}
        self.transfers = {}
        self.absences = {}
        self.end_ms = None

    def faces(self, at, body):
        age = body.get("age_ms")
        time = at - age if age is not None else None
        self.end_ms = at
        for face in body.get("faces") or []:
            key = face["id"]
            self.pictures[key].append((at, time, (body.get("again") or {}).get(key), face.get("follows")))

    def take(self, world):
        here = {p["visit"]["id"]: p for p in world.get("people") or [] if (p.get("visit") or {}).get("id")}
        at = int(world.get("at_ms") or 0) * 1000
        if not at:
            return
        if self.at and at < self.at:
            sys.exit("Clock reset. Count one boot at a time.")
        was = len(self.born)
        # Keep only the first return on which a candidate replaces this visit.
        for old in here.keys() - self.look:
            for gone in self.look - here.keys():
                self.transfers.setdefault((gone, old), (at, aliases(here[old])))
        # why_anew chooses only the most recently lost visit(s). Ties have
        # the same gap on the world clock even if no raw id can be matched.
        newest = max((t for v, t in self.last.items() if v not in here), default=None)
        super().take(world)
        for visit, _, lost in self.born[was:]:
            if lost:
                self.absences[visit] = (at - newest) / 1000
            person = here[visit]
            # Track is the world's guess. A face's own ids follow the eyes.
            own = (person.get("face") or {}).get("ids") or [person["track"]]
            self.start[visit] = own[-1], {v: self.latest[v] for v in lost}
        for visit, person in here.items():
            self.latest[visit] = aliases(person)

    def joined(self):
        for visit, _, lost in self.born:
            if self.came_of(visit, lost) != "joined":
                continue
            key, previous = self.start[visit]
            matches = [(old, self.transfers[visit, old]) for old in lost if (visit, old) in self.transfers]
            when = min(t for _, (t, _) in matches)
            carried = [old for old, (t, ids) in matches if t == when and key in ids]
            prior = previous[carried[0]] if len(carried) == 1 else set()
            yield key, prior, (when - self.first[visit]) / 1000, self.absences[visit]

    def measure(self, key, previous):
        """Look at the raw ids. Never subtract the visit's recognition time."""
        looks = self.pictures.get(key)
        if not looks:
            return None, "new id missing", None, None
        first, taken, again, follows = looks[0]
        reason, gap = "", None
        if not previous:
            reason = "no unique transfer"
        elif key in previous:
            reason = "id already on previous visit"
        else:
            last = [pic for old in previous for pic in self.pictures.get(old, []) if pic[0] <= first]
            if not last:
                reason = "previous picture missing"
            else:
                at, old_time, _, _ = max(last, key=lambda pic: pic[0])
                if at == first:
                    reason = "both in one look"
                elif old_time is None or taken is None:
                    reason = "picture age missing"
                elif taken <= old_time:
                    reason = "picture order unclear"
                else:
                    gap = taken - old_time
        now = (again, follows)
        links = [pic[2:] for pic in looks if first <= pic[0] <= first + WINDOW]
        # A link to an unrelated id is not evidence for this particular join.
        def marks(pairs):
            a, f = zip(*pairs)
            return (any(a), any(f), bool(previous.intersection(a)), bool(previous.intersection(f)))
        later = marks(links) if self.end_ms >= first + WINDOW else None
        return gap, reason, marks([now]), later


def times(label, values):
    if not values:
        return f"{label} (ms) | 0 | – | –"
    values = sorted(values)
    return f"{label} (ms) | {len(values)} | {values[len(values)//2]:g} | {values[int(.9*len(values))]:g}"


def report(count):
    joined = list(count.joined())
    rows = [count.measure(key, previous) for key, previous, _, _ in joined]
    problems = collections.Counter(reason for _, reason, _, _ in rows if reason)
    out = [f"{count.visits} visits, {len(count.born)} begun anew, {len(rows)} joined.",
           "measure | n | middle | nine in ten", "---|---:|---:|---:",
           times("last picture to first picture", [gap for gap, *_ in rows if gap is not None]),
           times("last old to first new world view", [gap for _, _, _, gap in joined]),
           times("first new visit to joined", [ms for _, _, ms, _ in joined])]
    out.append("")
    for reason, n in sorted(problems.items()):
        out.append(f"- gap unknown, {reason} = {n}")
    for offset, title in [(2, "first look"), (3, "through +2 s")]:
        out += ["", title, "gap vs 1500 ms | all | readable | again | follows | both | neither | again to old | follows to old | either to old",
                "---|" + "---:|" * 9]
        for group in (*BANDS, "all"):
            chosen = [row[offset] for row in rows if group == "all" or band(row[0]) == group]
            known = [x for x in chosen if x is not None]
            again, follows, old_a, old_f = map(sum, zip(*known)) if known else (0, 0, 0, 0)
            both = sum(a and f for a, f, _, _ in known)
            neither = sum(not (a or f) for a, f, _, _ in known)
            linked = sum(a or f for _, _, a, f in known)
            totals = [len(chosen), len(known), again, follows, both, neither, old_a, old_f, linked]
            out.append(group + " | " + " | ".join(map(str, totals)))
    return "\n".join(out)


def run(rows):
    count = Gaps()
    for at, topic, body in rows:
        if topic == FACES:
            count.faces(at, body)
        elif topic == WORLD:
            count.take(body)
    if not count.at or not count.pictures:
        sys.exit("Need world/state and populated humans/faces/tracked in this stretch.")
    return count


def test():
    def play(gap=700, age=100, again=None, follows=None, carried=True, ambiguous=False):
        def person(track, *ids):
            return {"track": track, "ids": [track, *ids], "visit": {"id": "visit-" + track}}

        def world(at, *people):
            return at, WORLD, {"at_ms": at, "people": list(people)}

        def eyes(at, *faces, delay=0, back=None):
            return at, FACES, {"age_ms": delay, "faces": [{"id": key, "follows": link} for key, link in faces],
                               "again": {"new": back} if back else {}}

        old = [person("a", "prior"), person("b")]
        now = 10000 + gap + (age or 0)
        before = ["new"] if carried else []
        after = [person("a", "prior", *before), person("b", *(before if ambiguous else []))]
        return run([
            eyes(10000, ("prior", None), ("b", None)), world(10010, *old),
            eyes(10100), world(10110),
            eyes(now, ("new", follows), delay=age, back=again), world(now+10, person("new")),
            eyes(now+700, ("new", None), back="prior"), world(now+710, *after),
            eyes(now+2000, ("new", "a")), eyes(now+2100, ("new", "b")),
        ])

    count = play(1500)
    assert list(count.joined()) == [("new", {"a", "prior"}, 700, 1600)]
    assert count.measure("new", {"a", "prior"}) == (1500, "", (False,)*4, (True,)*4)
    assert "equal | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 1" in report(count)
    assert "below | 1 | 1 | 1 | 1 | 1 | 0 | 0 | 1 | 1" in report(play(1499, again="b", follows="a"))
    assert "above | 1 | 1 | 0 | 0 | 0 | 1" in report(play(1501))
    assert "picture age missing = 1" in report(play(age=None))
    assert "no unique transfer = 1" in report(play(carried=False))
    assert "no unique transfer = 1" in report(play(ambiguous=True))
    count.end_ms -= 101
    assert "equal | 1 | 0 |" in report(count)
    assert count.measure("absent", set()) == (None, "new id missing", None, None)
    print("ok")


if __name__ == "__main__":
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        test()
    else:
        print(report(run(why_anew.read(paths, (WORLD, FACES), *span, timed=True))))
