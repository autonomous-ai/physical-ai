#!/usr/bin/env python3
"""Why the eyes said nothing of whoever began a sitting anew, one by one: never near enough, gone before a read, read once, or read and like nobody clearly.

    python3 -B -I why_silent.py --journal {JOURNAL of pai-eyes, its times as seconds since 1970} [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] PAI_WORLD FILE...
    python3 -B -I why_silent.py --test

`by_this_world.py` finds the sittings begun anew after nobody was in view, by this build's world and by its likeness of `Seat` (`Each`), so their number may
be off by a few from what the real `pai-seen` gives (`seats_by_this_world.py`). Of those the eyes told neither `again` nor `unlike` of the two, `pai-eyes`'s own
journal says what came of comparing the face, once it is gone: `f7 is gone: near for 2400 ms, prints 1, held against 3, most alike 0.21, told nothing`.

It prints counts and times alone: no passing id, no picture, no print, no name. FILE as in `by_this_world.py`; one stretch between two starts of the lamp at a time.

What it can't say: *when* a face that was told nothing was read, only how often, and for how long it was near. Where the eyes did speak, how long after the
face came is counted. `prints` are those that reached this comparison; faces read by the part that sees what somebody does aren't among them. `most alike` is the
likest of all who were out of view, and not of the one who had the sitting.

Bars, before any run, for the stretch from 10:45 on, 29 Dec:
- at least 20 told nothing, and a line in the journal for 9 in 10 of those that were near enough: else it says nothing, and nothing is built by it
- one of the three has half of them or more, and that is tried first: *hardly read* (near for 2 s and never read, or read once): a second read.
  *Read twice or more and like nobody*: the eyes tell that they have looked. *Never near enough, or gone before a read*: the eyes can't help there
- none has half: nothing is built by this count
"""
import argparse, bisect, collections, contextlib, datetime, gzip, importlib.util, io, pathlib, re, statistics, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ws = btw.ws

GONE = re.compile(r"pai-eyes: f(\d+) is gone: near for (\d+) ms, prints (\d+), held against (\d+), (?:most alike (-?\d+\.\d+)|nobody to be like), told (here before|somebody else|nothing)")
WHEN = re.compile(r"(\d{9,10}\.\d+) ")
# `who.rs`: tall enough to be read, one person at or over, plainly another under; how often the nearest is read. A line comes once the id is let go.
NEAR, SAME, OTHER, EVERY_MS, LET_GO_MS = 0.1, 0.363, 0.30, 2_000, 60_000
FAR, NO_LINE, BEFORE, NEVER, NOBODY, ONCE, OFTEN, SPOKE = ("never near enough to be read", "near enough, and no line in the journal", "gone before a read: near for under 2 s",
    "near for 2 s and more, and never read", "read, and nobody out of view had been read", "read once, and like nobody clearly",
    "read twice or more, and like nobody clearly", "the eyes said something, but not of these two")
MENDS = (("hardly read: a second read", (NEVER, ONCE)), ("read, and like nobody: tell that they have looked", (OFTEN,)), ("the eyes can't help there", (FAR, BEFORE)))
Line = collections.namedtuple("Line", "at near prints people most told")


def journal(names):
    """By passing id, what the eyes wrote once it was gone. A line without a time stops the count."""
    found = {}
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as texts:
            for text in texts:
                if one := GONE.search(text):
                    when = WHEN.match(text)
                    if not when:
                        sys.exit("No count: the journal's times aren't seconds since 1970.")
                    found.setdefault("f" + one[1], []).append(Line(float(when[1]) * 1000, int(one[2]), int(one[3]), int(one[4]), one[5] and float(one[5]), one[6]))
    if not found:
        sys.exit("No count: no line of a face that has gone in the journal.")
    for lines in found.values():
        lines.sort()
    return found


class Looks:
    """When each passing id was in a look, and how tall."""
    def __init__(self, rows):
        self.of, self.told = {}, {}
        for at, topic, body in rows:
            if topic != ws.FACES:
                continue
            for face in body.get("faces") or []:
                self.of.setdefault(face["id"], []).append((at, face["ymax"] - face["ymin"]))
            for name in {**(body.get("again") or {}), **(body.get("unlike") or {})}:
                self.told.setdefault(name, []).append(at)

    def visit(self, name, at):
        """The looks of this id around that time: one that comes a second time after the eyes began anew is another face."""
        looks = self.of.get(name, [])
        last = bisect.bisect_right(looks, (at, 9))
        if not last:
            return []       # not seen by then: whoever has the id later is somebody else
        first = last - 1
        while first and looks[first][0] - looks[first - 1][0] <= LET_GO_MS:
            first -= 1
        while last < len(looks) and looks[last][0] - looks[last - 1][0] <= LET_GO_MS:
            last += 1
        return looks[first:last]


def line_of(written, looks, name, at):
    """The journal's line of this visit: the first one behind its last look."""
    visit = looks.visit(name, at)
    if not visit:
        return None, visit
    return next((one for one in written.get(name, []) if -1_000 <= one.at - visit[-1][0] <= LET_GO_MS), None), visit


def kind(line, visit):
    if not line:
        return NO_LINE if any(tall >= NEAR for _, tall in visit) else FAR
    if line.told != "nothing":
        return SPOKE
    if not line.prints:
        return BEFORE if line.near < EVERY_MS else NEVER
    if not line.people:
        return NOBODY
    return ONCE if line.prints == 1 else OFTEN


def cases(rows, written):
    """Each sitting begun anew after nobody was in view, with what is known of the two faces."""
    way, _ = btw.why(rows, btw.Each())
    looks, found, spoke = Looks(rows), [], []
    for one in way.changes:
        if not one["closed"] or one["back"]:
            continue
        name = max(one["ids"], key=lambda each: one["high"].get(each, 0))
        line, visit = line_of(written, looks, name, one["at"])
        if one["said"] != "the eyes never said":
            told = [at for at in looks.told.get(name, []) if visit and visit[0][0] <= at <= visit[-1][0]]
            spoke.append((one["said"], told[0] - visit[0][0] if told else None))
            continue
        before = [line_of(written, looks, was, one["gone"] or one["at"])[0] for was in one["was_ids"]]
        read = max((was.prints for was in before if was), default=None)
        found.append((kind(line, visit), line, read, visit[-1][0] - visit[0][0] if visit else 0))
    return found, spoke, way.did["begins anew: the world has no number for it"]


def middle(values):
    return f"{statistics.median(values) / 1000:.1f} s" if values else ""


def show(found, spoke, no_number):
    print(f"**Begun anew after nobody was in view: {len(found) + len(spoke) + no_number}.** The eyes said nothing of the two: {len(found)}; they spoke: {len(spoke)}; "
          f"the world had no number for them: {no_number}\n")
    print("| the new face | times | in view, the middle | near, the middle | most alike under 0.30 | 0.30 to 0.36 | 0.36 and over | the one before: read twice or more | once | never | no line |")
    print("|---|" + "---:|" * 10)
    by = collections.defaultdict(list)
    for what, *rest in found:
        by[what].append(rest)
    for what in (FAR, BEFORE, NEVER, ONCE, OFTEN, NOBODY, SPOKE, NO_LINE):
        some = by[what]
        most = [line.most for line, _, _ in some if line and line.most is not None]
        reads = [read for _, read, _ in some]
        print(f"| {what} | {len(some)} | {middle([seen for _, _, seen in some])} | {middle([line.near for line, _, _ in some if line])} | "
              f"{sum(how < OTHER for how in most)} | {sum(OTHER <= how < SAME for how in most)} | {sum(how >= SAME for how in most)} | "
              f"{sum(read is not None and read > 1 for read in reads)} | {reads.count(1)} | {reads.count(0)} | {reads.count(None)} |")
    plain = sum(line.most is not None and line.most < OTHER and (read or 0) > 1 for line, read, _ in by[ONCE])
    print(f"\n- read once, under 0.30, and the one before read twice or more, so that a second read like the first would have said \"somebody else\": {plain} of {len(by[ONCE])}")
    for said in sorted({said for said, _ in spoke}):
        after = [ms for what, ms in spoke if what == said and ms is not None]
        print(f"- {said}: {sum(what == said for what, _ in spoke)}, told {middle(after) or 'at another time'} after the face came, the middle")
    near = [one for one in found if one[0] != FAR]
    have = sum(one[0] != NO_LINE for one in near)
    enough, lines = len(found) >= 20, bool(near) and have * 10 >= len(near) * 9
    print(f"\n- told nothing: {len(found)} · bar at least 20: {'held' if enough else '**missed**'}")
    print(f"- near enough, and with their line: {have} of {len(near)} · bar 9 in 10: {'held' if lines else '**missed**' if near else 'no word, none was near enough'}")
    for mend, kinds in MENDS:
        n = sum(len(by[what]) for what in kinds)
        print(f"- {mend}: {n} of {len(found)} · bar half: {'no word, a bar above is missed' if not (enough and lines) else 'held' if n * 2 >= len(found) else 'missed'}")


def count(program, names, ends, written):
    with tempfile.TemporaryDirectory(prefix="why-silent-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        ahead, rows, topics = btw.record(names, ends, recording)
        if not any(topic == ws.WORLD for _, topic, _ in rows):
            sys.exit("No count: no word of the world in this window.")
        new, _ = btw.by_world(program, recording, ahead, folder)
    missing = [topic for topic in btw.WANTED if topic not in topics]
    print(f"**Not in the record: {', '.join(missing)}**\n" if missing else "All the world leans on is in the record.\n")
    twice = sum(len(lines) > 1 for name, lines in ((name, [one for one in lines if (ends[0] or 0) <= one.at <= (ends[1] or 1e15)]) for name, lines in written.items()))
    if twice:
        print(f"The eyes began anew within the window: {twice} passing ids came twice, and are told apart by their time.\n")
    fresh = iter(new)
    show(*cases([(at, topic, next(fresh)[1] if topic == ws.WORLD else body) for at, topic, body in rows], written))


def test():
    def face(name, tall=0.2):
        return {"id": name, "xmin": 0.4, "xmax": 0.5, "ymin": 0.3, "ymax": 0.3 + tall}

    def play(looks, texts, **eyes):
        """One look a second: who is in it. Whoever is named has their own number, and is near."""
        rows = []
        for n, seen in enumerate(looks):
            at, whose = 1_798_510_000_000 + n * 1000, btw.Whose({one["id"]: one["id"] for one in seen})
            whose.near = frozenset(whose)
            rows += [(at, ws.PRESENCE, {"someone": bool(seen), "nobody_s": 0 if seen else 3}), (at + 1, ws.WORLD, whose), (at + 2, ws.FACES, {"faces": seen, **(eyes if seen else {})})]
        with tempfile.TemporaryDirectory(prefix="why-silent-test-") as folder:
            name = pathlib.Path(folder) / "journal"
            name.write_text("".join(f"{1_798_510_000 + at}.250000 lamp pai-eyes[7]: pai-eyes: {text}\n" for at, text in texts))
            return cases(rows, journal([name]))
    a, b, small = [face("f1")], [face("f2")], [face("f2", 0.05)]
    was = (6, "f1 is gone: near for 2000 ms, prints 3, held against 0, nobody to be like, told nothing")
    says = lambda near, prints, people, most, told="nothing": (13, f"f2 is gone: near for {near} ms, prints {prints}, held against {people}, {most}, told {told}")  # noqa: E731
    looks = [a, a, a, [], [], [], b, b, b, [], [], [], [], []]
    for line, what in ((says(800, 0, 0, "nobody to be like"), BEFORE), (says(2000, 0, 0, "nobody to be like"), NEVER), (says(2000, 1, 1, "most alike 0.21"), ONCE),
                       (says(2000, 2, 1, "most alike 0.33"), OFTEN), (says(2000, 1, 0, "nobody to be like"), NOBODY), (says(2000, 3, 2, "most alike -0.02", "somebody else"), SPOKE)):
        found, spoke, _ = play(looks, [was, line])
        assert [one[0] for one in found] == [what] and not spoke, (found, what)
        assert found[0][2] == 3 and found[0][3] == 2000, "the one before was read three times"
    assert [one[0] for one in play(looks, [was])[0]] == [NO_LINE]
    assert [one[0] for one in play([small if look is b else look for look in looks], [was])[0]] == [FAR]
    assert [one[0] for one in play(looks, [was, (300, says(2000, 1, 1, "most alike 0.21")[1])])[0]] == [NO_LINE], "a line of another face under the same id, minutes later"
    # Learn on #13122, 29 Dec: seen in one look and without a line, and much later the eyes, begun anew, give the same id to another face, with a line of its own.
    short = looks[:7] + [[]] * 100 + [b, b, b] + [[]] * 9
    later = (120, says(2000, 2, 1, "most alike 0.21")[1])
    assert [(one[0], one[3]) for one in play(short, [was, later])[0]][0] == (NO_LINE, 0), "a later use of an id fills no earlier hole"
    seen = Looks([(at, ws.FACES, {"faces": b}) for at in (100_000, 101_000, 300_000)])
    assert [[at for at, _ in seen.visit("f2", when)] for when in (99_999, 100_000, 101_500, 299_999, 300_000)] == [[], [100_000, 101_000], [100_000, 101_000], [100_000, 101_000], [300_000]]
    assert Looks([]).visit("f2", 1) == []
    assert play(looks, [was, says(2000, 3, 1, "most alike 0.10", "somebody else")], unlike={"f2": ["f1"]})[:2] == ([], [("somebody else, by the eyes", 0)])
    assert play([a, a, a, [], [], [], a, a], [was])[0] == [], "the same one is no sitting begun anew"
    for text in ("f1 is gone: near for 1 ms, prints 0, held against 0, nobody to be like, told nothing", "nothing of the kind"):
        with tempfile.TemporaryDirectory(prefix="why-silent-test-") as folder:
            name = pathlib.Path(folder) / "journal"
            name.write_text(f"Dec 29 12:00:00 lamp pai-eyes[7]: pai-eyes: {text}\n")
            try:
                journal([name])
            except SystemExit as no:
                assert str(no).startswith("No count"), no
            else:
                raise AssertionError("counted without a time, or without a line")
    with contextlib.redirect_stdout(io.StringIO()) as said:
        show([(FAR, None, 3, 0)] * 25, [], 0)
    assert "with their line: 0 of 0 · bar 9 in 10: no word" in said.getvalue() and "can't help there: 25 of 25 · bar half: no word" in said.getvalue()
    show(*play(looks, [was, says(2000, 1, 1, "most alike 0.21")]))
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--journal", action="append", required=True)
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("program")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    written = journal(args.journal)
    with tempfile.TemporaryDirectory(prefix="why-silent-") as folder:
        count(args.program, btw.in_order(args.files, folder, ends), ends, written)


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)  # why there's no count belongs in the print
        raise
