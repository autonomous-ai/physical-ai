#!/usr/bin/env python3
"""A line is named by the lips before its last second is read. How many of those names go, or become another's, once it is read to its end?

    cargo build --release --locked -p pai-world     (from os/)
    python3 -B -I named_to_the_end.py PAI_WORLD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I named_to_the_end.py --test [PAI_WORLD]      with it, a short day made up here goes all the way through the program

Rooms 16's stretch (29 Dec, #13080): somebody out of view talks for five seconds, a listener leads after four, nobody after the fifth. The world kept the first
name. The day's record goes through this build's `pai-world replay` (`by_this_world.py`), and of each line it is counted what its entry said when it was first
there and what it said last. Who a face is, is taken as the world has it at that moment, and never looked up later: an id may be another's by then (Learn, 29 Dec). One
number (`people[].face.n`) is one very face. Another number on the same track, or one that the eyes' print or nothing at all ties to the first, can't be told: it is
counted by itself, and a bar holds only if it holds with those counted as changed. FILE as there. Only counts are printed: no word, name, id or time of day.

It can't tell who really spoke: nobody wrote that down. So it shows how much the mend changes, and not that each change is right.

**Bars, before any run.** Fewer than 20 names have no verdict.
- of the lines with a name at first, at most 1 in 10 lose it or get another's: else the lips' own bar is too low, and this mend only hides that
- of what changes, 9 in 10 within 2.5 s of the entry's first moment: later than that the answer has begun
"""
import argparse, collections, datetime, json, pathlib, subprocess, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import by_this_world as world  # noqa: E402

SOON_US, KINDS = 2_500_000, ("a name stayed", "a name went", "another's name came", "the same or another, can't be told", "a name came late", "never a name")
CHANGED, UNSURE = KINDS[1:3], KINDS[3]


Face = collections.namedtuple("Face", "id n was track")


def same(one, other):
    """Whether two faces are one and the same; None where that can't be told."""
    if one is None or other is None:
        return one is other
    if one.id == other.id or one.n is not None and one.n == other.n:
        return True
    if None in (one.n, other.n) or one.n in other.was or other.n in one.was or one.track == other.track:
        return None
    return False


class Lines:
    """Of each line's entry: the face it named at first, the one it names now, and when that changed last."""
    def __init__(self):
        self.kept, self.faces = {}, {}

    def moment(self, at_us, state, said_by):
        for one in state.get("people") or []:
            face = one.get("face") or {}
            self.faces.update({name: Face(name, face.get("n"), tuple(face.get("was") or ()), one.get("track")) for name in face.get("ids") or []})
        for line, name in said_by:
            face = None if name is None else self.faces.get(name, Face(name, None, (), None))
            first, began, last, changed = self.kept.get(line, (face, at_us, face, at_us))
            self.kept[line] = first, began, face, changed if same(last, face) else at_us

    def told(self):
        found, soon = collections.Counter(), collections.Counter()
        for first, began, last, changed in self.kept.values():
            if first is None:
                kind = KINDS[5] if last is None else KINDS[4]
            elif last is None:
                kind = KINDS[1]
            else:
                kind = {True: KINDS[0], False: KINDS[2], None: UNSURE}[same(first, last)]
            found[kind] += 1
            soon[kind] += changed - began <= SOON_US
        return found, soon


def verdict(sure, unsure):
    """A bar's word: `sure` leaves out what can't be told, `unsure` counts it as changed."""
    return "can't be told" if sure != unsure else "held" if sure else "**missed**"


def show(found, soon):
    if not sum(found.values()):
        sys.exit("**No line heard came through the replay: this is no count.**")
    print("| of the lines heard | all | within 2.5 s |\n|---|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | {found[kind]} | {soon[kind] if kind in KINDS[1:5] else ''} |")
    named, other = sum(found[kind] for kind in KINDS[:4]), sum(found[kind] for kind in CHANGED)
    most = other + found[UNSURE]
    print(f"- names that went or became another's: {other} of {named}, at most {most} · bar 1 in 10: "
          + (verdict(other * 10 <= named, most * 10 <= named) if named >= 20 else "too few"))
    quick = sum(soon[kind] for kind in CHANGED)
    all_quick = quick + soon[UNSURE]
    print(f"- those within 2.5 s: {quick} of {other}, with what can't be told {all_quick} of {most} · bar 9 in 10: "
          + (verdict(quick * 10 >= other * 9, all_quick * 10 >= most * 9) if most else "none changed"))


def count(program, names, ends):
    lines = Lines()
    with tempfile.TemporaryDirectory(prefix="to-the-end-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        _, _, topics = world.record(names, ends, recording)
        missing = [topic for topic in world.WANTED if topic not in topics]
        print(f"**Not in the record: {', '.join(missing)}**\n" if missing else "All it leans on is there.\n")
        with open(pathlib.Path(folder) / "why", "w+") as why:
            run = subprocess.Popen([program, "replay", str(recording)], stdout=subprocess.PIPE, stderr=why, text=True)
            for text in run.stdout:
                one = json.loads(text)
                if "said_by" not in one:
                    sys.exit("**This pai-world's replay doesn't tell who said a line: build it at this script's head.**")
                lines.moment(one["at_us"], one["replayed"], one["said_by"])
            if run.wait():
                why.seek(0)
                sys.exit("pai-world: " + why.read()[-300:])
    show(*lines.told())
    return lines.told()[0]


def through(program):
    """Rooms 16's five seconds, and five in which one of the two speaks to the end, through the program itself."""
    listen = [(-1.164, -0.956), (-0.820, -0.508), (-0.864, 0.628), (-0.234, 0.907), (-0.249, -1.671)]
    rows, start = [], 1_800_000_000_000
    for line, fits in (("l-1", listen), ("l-2", [(-3.0, 1.0)] * 5)):
        rows.append((start + 5_100, "hearing/line", {"line": line, "final": True, "called": {"open": False}, "start_us": start * 1000, "opened": "person",
                                                     "words": "x", "sound": {"for_ms": 5000}}))
        for ms in range(0, 9000, 200):
            read, faces = min(ms // 1000 - 2, 4), []
            for n in (0, 1):
                speaking = {"state": "unknown", "score": 0.0}
                if read >= 0:
                    speaking["lips"] = {"fit": fits[read][n], "end_us": (start + (read + 1) * 1000) * 1000}
                faces.append({"id": f"f{n + 1}", "xmin": 0.3, "ymin": 0.1, "xmax": 0.5, "ymax": 0.4 - 0.01 * n, "confidence": 0.9, "yaw": None, "facing": True,
                              "speaking": speaking})
            rows += [(start + ms, "room/presence", {"someone": True, "someone_now": True, "nobody_s": 0}), (start + ms + 1, "humans/faces/tracked", {"faces": faces}),
                     (start + ms + 150, "world/state", {"people": [], "quiet_hours": False})]
        start += 40_000
    with tempfile.TemporaryDirectory(prefix="made-up-") as folder:
        day = pathlib.Path(folder) / "bus.jsonl"
        day.write_text("".join(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in sorted(rows, key=lambda row: row[0])))
        found = count(program, [str(day)], [None, None])
    assert (found[KINDS[0]], found[KINDS[1]], sum(found.values())) == (1, 1, 2), found
    print("through the program itself: green")


def test():
    def person(track, n, *ids, was=()):
        return {"track": track, "ids": ["a", "b", "c", "d", "e"], "face": {"n": n, "was": list(was), "ids": list(ids)}}

    def play(*moments):
        """(second, people, {line: face}) one after another."""
        lines = Lines()
        for second, people, said in moments:
            lines.moment(int(second * 1_000_000), {"people": people}, list(said.items()))
        found, soon = lines.told()
        return dict(+found), dict(+soon)
    ana, bo = person("t1", 1, "a"), person("t2", 2, "b")
    stayed, went, other, unsure, late, never = KINDS
    assert play((0, [ana, bo], {"l": "a"}), (9, [], {})) == ({stayed: 1}, {stayed: 1})
    assert play((0, [ana, bo], {"l": "a"}), (2, [ana, bo], {"l": None})) == ({went: 1}, {went: 1})
    assert play((0, [ana, bo], {"l": "a"}), (2.5, [ana, bo], {"l": "b"})) == ({other: 1}, {other: 1})
    assert play((0, [ana, bo], {"l": "a"}), (3, [ana, bo], {"l": "b"})) == ({other: 1}, {})
    assert play((0, [ana], {"l": None}), (2, [ana], {"l": "a"})) == ({late: 1}, {late: 1})
    assert play((0, [ana], {"l": None})) == ({never: 1}, {never: 1})
    # A new id of the very face is no change, neither of whom nor of when.
    again = person("t1", 1, "a", "c")
    assert play((0, [ana], {"l": "a"}), (3, [again], {"l": "c"})) == ({stayed: 1}, {stayed: 1})
    assert play((0, [ana, bo], {"l": "b"}), (1, [ana, bo], {"l": "a"}), (3.1, [again, bo], {"l": "c"})) == ({other: 1}, {other: 1})
    # Another face on the same track, one the print takes for the first, and one that isn't there: nobody can tell.
    for people in ([person("t1", 3, "d")], [person("t9", 3, "d", was=[1])], []):
        assert play((0, [ana], {"l": "a"}), (1, people, {"l": "d"})) == ({unsure: 1}, {unsure: 1}), people
    # An id that is somebody else's later says nothing of a line that was told before.
    assert play((0, [ana, bo], {"l": "a"}), (1, [again], {"l": "c"}), (60, [person("t7", 7, "c")], {})) == ({stayed: 1}, {stayed: 1})
    # Learn's twenty: two went, one on a guessed track is another number. The bar can't be said to hold.
    twenty = {f"l{n}": "a" for n in range(20)}
    found, soon = play((0, [ana], twenty), (1, [ana, person("t1", 3, "d")], {"l0": None, "l1": None, "l2": "d"}))
    assert found == {stayed: 17, went: 2, unsure: 1}, found
    assert (verdict(True, True), verdict(True, False), verdict(False, False)) == ("held", "can't be told", "**missed**")
    show(collections.Counter(found), collections.Counter(soon))
    print("the script's own test: green")


def main():
    if sys.argv[1:2] == ["--test"]:
        test()
        return through(sys.argv[2]) if sys.argv[2:] else None
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("program")
    ask.add_argument("--day", default=datetime.datetime.now(datetime.timezone(datetime.timedelta(hours=7))).strftime("%Y-%m-%d"))
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("files", nargs="+")
    asked = ask.parse_args()
    zone = datetime.timezone(datetime.timedelta(hours=7))
    ends = [datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=zone).timestamp() * 1000 for clock in (asked.since, asked.until)]
    count(asked.program, sorted(asked.files, key=lambda name: next(world.lines(name), (0,))[0]), ends)


if __name__ == "__main__":
    main()
