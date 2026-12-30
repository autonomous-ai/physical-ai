#!/usr/bin/env python3
"""Why did a visit begin anew while somebody was at the lamp? By which of the ways in `pai-world` (`view.rs`: `lost`, `as_itself`), and what it was
in the end: the same person, somebody else, or a face that was none.

    why_anew.py BUS*.jsonl.gz [--day 2026-12-30 --from 12:30 --to 13:28]
    why_anew.py --test

Reads one topic, `world/state`, whole: a line `{"t", "at", "b"}` or a recorder's `{"header", "payload_b64"}`. Prints counts alone: no name, no id, no time.
A visit that begins with nobody there, or once the last face was gone for a minute (`STAY_US`), is a coming and is not counted.
"""
import argparse, base64, collections, datetime, glob, gzip, json, sys

STAY = 60_000_000  # `STAY_US` in `pai-world`
BRIEF = 2_000_000  # `GONE_US`: a face held no longer than this is never told as somebody who came
ICT = datetime.timezone(datetime.timedelta(hours=7))
WAYS = {
    "undone": "taken for the lost one, and a print or a name undid it",
    "one more": "all the others are in view: one face more",
    "two new": "two or more new faces in one look",
    "two lost": "two or more lost in the same look: it may be either's",
    "one for one": "one lost, one new, and still not gone on with",
}
ENDS = {
    "same": "the same person, by the name",
    "other": "somebody else: everybody it may have been has a name, and another one",
    "joined": "the lost one's visit goes on and this one is gone in the same look: the same person after all, known late",
    "back": "everybody it may have been is there again beside it, so it was another",
    "one back": "one of those it may have been is there again beside it: it may well be the other",
    "left": "gone, and the lost one is there again later: nobody can say",
    "brief": "gone again within 2 s, nobody else came of it",
    "stays": "no name; the lost one never came back: most likely the same person",
    "came": "nobody was lost, and it stays: somebody more",
}


def read(paths, topics, start=None, end=None, when=False, boot=False):
    """Each message of `topics` in the order of the files: its topic and its body, and with `when` the time it was sent, in ms; or with `boot` which start of the program said it, where the record has that."""
    marks = [f'"{topic}"' for topic in topics]
    for path in paths:
        opened = gzip.open(path, "rt") if path.endswith(".gz") else open(path)
        with opened as lines:
            try:
                for line in lines:
                    if not any(mark in line for mark in marks):
                        continue
                    try:
                        one = json.loads(line)
                    except ValueError:
                        continue
                    coded = "payload_b64" in one
                    topic = one["header"].get("topic") if coded else one.get("t")
                    if topic not in topics:
                        continue
                    at = one["header"].get("at_unix_ms") or one.get("recv_unix_ms") if coded else one.get("at")
                    if at and at > 1e14:
                        at /= 1000
                    if start and (not at or not start <= at / 1000 < end):
                        continue
                    body = json.loads(base64.b64decode(one["payload_b64"])) if coded else one.get("b") or {}
                    yield (topic, body, at) if when else (topic, body, one["header"].get("boot") if coded else None) if boot else (topic, body)
            except EOFError:
                pass  # still being written


def asked(text):
    """What both scripts are asked with: the files in their order, and the stretch."""
    parser = argparse.ArgumentParser(description=text, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("bus", nargs="*")
    parser.add_argument("--day")
    parser.add_argument("--from", dest="start")
    parser.add_argument("--to", dest="end")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    span = (None, None)
    if args.day:
        span = [datetime.datetime.strptime(f"{args.day} {t}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() for t in (args.start, args.end)]
    return args.test, sorted(p for path in args.bus for p in (glob.glob(path) or [path])), span


class Count:
    def __init__(self):
        self.last = {}  # visit -> when it was last seen
        self.look = set()
        self.names = {}  # visit -> memory's ids it was told by
        self.first = {}
        self.born = []  # [visit, way, whom it may have been]
        self.back = collections.defaultdict(list)  # visit -> when it came back after being lost, and who went and who was there in that look
        self.late = []  # after how long one was known to be the lost one
        self.comings, self.visits, self.at, self.gaps = 0, 0, None, []
        self.before = None
        self.began = None

    def take(self, world):
        at = int(world.get("at_ms") or 0) * 1000
        if not at:
            return
        if self.at and at < self.at:  # another boot's clock
            self.last, self.look = {}, set()
        self.began = self.began or at
        self.before, self.at = self.at, at
        here = {}
        for one in world.get("people") or []:
            visit = (one.get("visit") or {}).get("id")
            if visit:
                here[visit] = one
        new = [visit for visit in here if visit not in self.first]
        lost = {v: t for v, t in self.last.items() if v not in here and at - t < STAY}
        there = bool(lost) or any(v not in new for v in here)
        for visit in here:
            if visit in self.last and visit not in self.look:
                self.back[visit].append((at, self.look - set(here), set(here)))
        for visit in new:
            self.visits += 1
            self.first[visit] = at
            if not there or self.began == at:
                self.comings += 1
                continue
            newest = max(lost.values(), default=0)
            last = [v for v, t in lost.items() if t == newest]
            since = visit.split("-")[1] if visit.count("-") >= 2 else ""
            # Its stay is told from when the face came. There before the last picture already, it was told as somebody else till now.
            if since.isdigit() and self.before and int(since) <= self.before:
                way = "undone"
            elif len(new) > 1:
                way = "two new"
            elif not lost:
                way = "one more"
            elif len(last) > 1:
                way = "two lost"
            else:
                way = "one for one"
                self.gaps.append((at - newest) / 1e6)
            self.born.append((visit, way, last or sorted(lost)))
        for visit, one in here.items():
            self.last[visit] = at
            if one.get("person"):
                self.names.setdefault(visit, set()).add(one["person"])
        self.look = set(here)

    def came_of(self, visit, before):
        mine = self.names.get(visit, set())
        theirs = [self.names.get(one, set()) for one in before]
        if any(mine & names for names in theirs):
            return "same"
        if mine and theirs and all(theirs):
            return "other"
        began = self.first[visit]
        backs = sorted((at, visit in went, visit in there) for one in before for at, went, there in self.back[one] if began <= at < began + STAY)
        if any(went for _, went, _ in backs):
            self.late.append((next(at for at, went, _ in backs if went) - began) / 1e6)
            return "joined"
        beside = {one for one in before for at, _, there in self.back[one] if began <= at < began + STAY and visit in there}
        if beside:
            return "back" if beside == set(before) else "one back"
        if backs:
            return "left"
        if self.last.get(visit, began) - began < BRIEF:
            return "brief"
        if not before:
            return "came"
        return "stays"

    def told(self):
        table = collections.Counter((way, self.came_of(visit, before)) for visit, way, before in self.born)
        ends = list(ENDS)
        out = [f"{self.visits} visits, {self.comings} of them a coming with nobody there; {len(self.born)} begun anew while somebody was there", ""]
        out += ["| the way | " + " | ".join(ends) + " | all |", "|---|" + "---:|" * (len(ends) + 1)]
        for way, says in WAYS.items():
            row = [table[way, end] for end in ends]
            out.append(f"| **{way}**: {says} | " + " | ".join(map(str, row)) + f" | {sum(row)} |")
        column = [sum(table[way, end] for way in WAYS) for end in ends]
        out.append("| all | " + " | ".join(map(str, column)) + f" | {sum(column)} |")
        out += [""] + [f"- *{end}*: {says}" for end, says in ENDS.items()]
        if self.gaps:
            gaps = sorted(self.gaps)
            out.append(f"- one for one: the lost one was gone {gaps[len(gaps) // 2]:.1f} s in the middle, {gaps[int(len(gaps) * 0.9)]:.1f} s nine in ten")
        if self.late:
            late = sorted(self.late)
            out.append(f"- joined: known after {late[len(late) // 2]:.1f} s in the middle, {late[int(len(late) * 0.9)]:.1f} s nine in ten")
        return "\n".join(out)


def test():
    def play(*looks):
        """Each look: second, then (visit's track, since when, name)."""
        count = Count()
        for second, *people in looks:
            told = [{"track": t, "visit": {"id": f"visit-{int(s * 1e6)}-{t}"}, "person": name} for t, s, name in people]
            count.take({"at_ms": 1_000_000 + int(second * 1000), "people": told})
        return [(way, count.came_of(visit, before)) for visit, way, before in count.born], count

    o = 1000  # the clock's offset in seconds
    a, b, c, d = ("a", o, None), ("b", o, None), ("c", o + 5, None), ("d", o + 5, None)
    # Two sit there, both are lost in one look, and come again under new ids: two at once.
    assert play((0, a, b), (3,), (5, c, d), (70, c, d))[0] == [("two new", "stays")] * 2
    # Only one of the two comes again at first.
    assert play((0, a, b), (3,), (5, c), (70, c))[0] == [("two lost", "stays")]
    # One lost and one new.
    assert play((0, a, b), (3, a), (5, a, c), (70, a, c))[0] == [("one for one", "stays")]
    # A second face beside one that stays: gone at once, or somebody.
    assert play((0, a), (5, a, c), (6, a), (70, a))[0] == [("one more", "brief")]
    # Bench M2 (b)'s four. Of two lost one is there again beside the new one, which may well be the other; only with both there it's neither.
    assert play((0, a, b), (3,), (5, c), (9, a, c), (70, a, c))[0] == [("two lost", "one back")]
    assert play((0, a, b), (3,), (5, c), (9, a, b, c), (70, a, c))[0] == [("two lost", "back")]
    assert play((0, a, b), (3,), (5, c, d), (9, a, d), (70, a, d))[0] == [("two new", "joined"), ("two new", "one back")]
    # One of the two had a name, and the new one another: it may be the other, whose name came only now.
    assert play((0, ("a", o, "p1"), b), (3,), (5, ("c", o + 5, "p2")), (70, ("c", o + 5, "p2")))[0] == [("two lost", "stays")]
    # Nobody was lost.
    assert play((0, a), (5, a, c), (70, a, c))[0] == [("one more", "came")]
    # The lost one is there again beside the new one.
    assert play((0, a), (3,), (5, c), (9, a, c))[0] == [("one for one", "back")]
    # The new one goes in the very look in which the lost one is there again: it was them. Gone before that, nobody can say.
    born, count = play((0, a), (3,), (5, c), (9, a), (70, a))
    assert born == [("one for one", "joined")] and count.late == [4.0], (born, count.late)
    assert play((0, a), (3,), (5, c), (7,), (9, a), (70, a))[0] == [("one for one", "left")]
    # Told as another first, since second 5, and by itself from second 9.
    assert play((0, a), (3,), (5, a), (9, c), (70, c))[0] == [("undone", "stays")]
    # By name.
    kim, lee = ("a", o, "p1"), ("c", o + 5, "p2")
    assert play((0, kim), (3,), (5, lee))[0] == [("one for one", "other")]
    assert play((0, kim), (3,), (5, ("c", o + 5, "p1")))[0] == [("one for one", "same")]
    # After more than a minute, and at the very first, it's a coming.
    born, count = play((0, a), (61.5, c))
    assert born == [] and count.comings == 2, (born, count.comings)
    assert "| all |" + " 0 |" * (len(ENDS) + 1) in count.told()
    print("ok")


def main():
    testing, paths, span = asked(__doc__)
    if testing:
        return test()
    count = Count()
    for _, world in read(paths, ("world/state",), *span):
        count.take(world)
    if not count.at:
        sys.exit("NOTHING READ: no world/state in that stretch")
    print(count.told())


if __name__ == "__main__":
    main()
