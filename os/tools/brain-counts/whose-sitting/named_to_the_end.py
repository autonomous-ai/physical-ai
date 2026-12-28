#!/usr/bin/env python3
"""A line is named by the lips before its last second is read. How many of those names go, or become another's, once it is read to its end?

    cargo build --release --locked -p pai-world     (from os/)
    python3 -B -I named_to_the_end.py PAI_WORLD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I named_to_the_end.py --test

Rooms 16's stretch (29 Dec, #13080): somebody out of view talks for five seconds, a listener leads after four, nobody after the fifth. The world kept the first
name. The day's record goes through this build's `pai-world replay` (`by_this_world.py`), and of each line it is counted what its entry said when it was first
there and what it said last. Somebody found again under a new passing id is the same one, as the world's `track` says. FILE as there. Only counts are printed: no word, name, id or time of day.

It can't tell who really spoke: nobody wrote that down. So it shows how much the mend changes, and not that each change is right.

**Bars, before any run.** Fewer than 20 names have no verdict.
- of the lines with a name at first, at most 1 in 10 lose it or get another's: else the lips' own bar is too low, and this mend only hides that
- of what changes, 9 in 10 within 2.5 s of the entry's first moment: later than that the answer has begun
"""
import argparse, collections, datetime, json, pathlib, subprocess, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import by_this_world as world  # noqa: E402

SOON_US, KINDS = 2_500_000, ("a name stayed", "a name went", "another's name came", "a name came late", "never a name")


class Lines:
    """Of each line's entry: the face it named at first, the one it names now, and when that changed last."""
    def __init__(self):
        self.kept, self.track = {}, {}

    def moment(self, at_us, state):
        for one in state.get("people") or []:
            self.track.update({name: one["track"] for name in one.get("ids") or [] if one.get("track")})
        for one in (state.get("happened") or {}).get("entries") or []:
            heard = one.get("heard")
            if not isinstance(heard, dict) or not one.get("ref"):
                continue
            face = heard.get("face")
            first, began, last, changed = self.kept.get(one["ref"], (face, at_us, face, at_us))
            self.kept[one["ref"]] = first, began, face, at_us if face != last else changed

    def told(self):
        found, soon = collections.Counter(), collections.Counter()
        for first, began, last, changed in self.kept.values():
            first, last = self.track.get(first, first), self.track.get(last, last)
            if first is None:
                kind = KINDS[4] if last is None else KINDS[3]
            else:
                kind = KINDS[0] if last == first else KINDS[1] if last is None else KINDS[2]
            found[kind] += 1
            soon[kind] += changed - began <= SOON_US
        return found, soon


def show(found, soon):
    print("| of the lines heard | all | within 2.5 s |\n|---|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | {found[kind]} | {soon[kind] if kind in KINDS[1:4] else ''} |")
    named, other = sum(found[kind] for kind in KINDS[:3]), found[KINDS[1]] + found[KINDS[2]]
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    print(f"- names that went or became another's: {other} of {named} · bar 1 in 10: {word(other * 10 <= named) if named >= 20 else 'too few'}")
    quick = soon[KINDS[1]] + soon[KINDS[2]]
    print(f"- those within 2.5 s: {quick} of {other} · bar 9 in 10: {word(quick * 10 >= other * 9) if other else 'none changed'}")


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
                lines.moment(one["at_us"], one["replayed"])
            if run.wait():
                why.seek(0)
                sys.exit("pai-world: " + why.read()[-300:])
    show(*lines.told())


def test():
    lines = Lines()
    says = {"stays": "aaaaaa", "goes": "aa....", "other": "aabbbb", "late": "..aaaa", "never": "......", "slow": "aaaaa.", "found again": "aacccc"}
    for n in range(6):
        entries = [{"ref": ref, "heard": {} if faces[n] == "." else {"face": faces[n]}} for ref, faces in says.items()]
        lines.moment(n * 1_000_000, {"people": [{"track": "a", "ids": ["a", "c"]}], "happened": {"entries": entries + [{"ref": "act"}]}})
    lines.moment(9_000_000, {})
    found, soon = lines.told()
    assert [found[kind] for kind in KINDS] == [2, 2, 1, 1, 1], found
    assert [soon[kind] for kind in KINDS[1:4]] == [1, 1, 1], soon
    show(found, soon)
    print("the script's own test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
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
