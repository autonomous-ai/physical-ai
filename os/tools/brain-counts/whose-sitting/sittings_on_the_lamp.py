#!/usr/bin/env python3
"""Whose sitting it is, by what a real lamp wrote down itself: no replay, no program run here.

    python3 -B -I sittings_on_the_lamp.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] JOURNAL...
    python3 -B -I sittings_on_the_lamp.py --test

JOURNAL is `pai-seen`'s, its times as seconds since 1970 (`short-unix`). The program writes a line as it keeps a sitting because nobody is in view, and one as
it goes on, or begins anew for another face, once somebody is (`Step::bare_line` in `keep.rs`). Those lines are counted and nothing else: no id, no number of a
person and no word is printed.

An opening: nobody was in view, and somebody is again while the sitting is still kept. Beside it, and in no share: sittings given up as nobody came for 120 s,
ended at once (stood up, forgotten, ...), and handed on to somebody else while the chair was never empty. What it can't say: whether it was right to begin anew,
as for somebody who really is another; and a sitting given back later, as that has no line.

Bar, before any run: of at least 200 openings at most 1 in 10 begins anew. Fewer: shown, no verdict.
"""
import argparse, collections, datetime, gzip, pathlib, re, sys, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE = re.compile(r"^(\d{9,10}\.\d+) \S+ pai-seen\[(\d+)\]: pai-seen: the sitting's timers (.*)$")
SEEN = re.compile(r"\bpai-seen\[\d+\]: ")
CLOSED = re.compile(r"kept unsaid for up to \d+ s: the gate closed \((\w+)\)")
ENDS = (("goes on: the gate opened again", "went on"), ("wiped: the gate opened again on another face", "begun anew"), ("wiped: the gate stayed closed", "nobody came"),
        ("wiped: somebody else is there now", "handed on"), ("wiped at once", "ended at once"))
ENOUGH = 200


def count(names, ends=(None, None)):
    """How each sitting that was kept went on, and what else the journal says."""
    found, rows = collections.Counter(), {}
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
            for text in lines:
                line = LINE.match(text)
                if line:
                    rows.setdefault((float(line[1]), line[2], line[3]))  # one that stands in two files is one
                elif "the sitting's timers" in text and SEEN.search(text):
                    sys.exit("No count: the journal's times aren't seconds since 1970.")
    program, kept = None, None
    for at, run, said in sorted(rows, key=lambda row: row[0]):
        if ends[0] is not None and at < ends[0] or ends[1] is not None and at >= ends[1]:
            continue
        if run != program:
            found["runs of the program"] += 1
            found["left open as the program ended"] += kept is not None
            program, kept = run, None
        closed = CLOSED.match(said)
        if closed:
            kept = closed[1]
            continue
        how = next((how for begins, how in ENDS if said.startswith(begins)), None)
        if not how:
            sys.exit("No count: a line of the sitting's that this script doesn't know. Its wording has changed in `keep.rs`.")
        # Kept while the gate was open: a new face took the place, and the chair was never empty.
        if how in ("went on", "begun anew") and kept != "nobody":
            how = "with no empty chair before it" if kept else "without its beginning"
        found[how] += 1
        kept = None
    return found


def show(found):
    openings = found["went on"] + found["begun anew"]
    if not openings:
        sys.exit("No count: no sitting in the journal that somebody came back to.")
    print("**Whose sitting it is, by the lamp's own journal**\n")
    print("| openings | went on | begun anew | of 100 |\n|---:|---:|---:|---:|")
    print(f"| {openings} | {found['went on']} | {found['begun anew']} | {100 * found['begun anew'] / openings:.1f} |\n")
    print("Beside it: " + ", ".join(f"{how} {found[how]}" for how in ("nobody came", "ended at once", "handed on", "with no empty chair before it",
                                    "without its beginning", "left open as the program ended", "runs of the program")) + "\n")
    held = found["begun anew"] * 10 <= openings
    print(f"- at most 1 in 10 begun anew, of at least {ENOUGH}: " + (f"too few, {openings}" if openings < ENOUGH else "held" if held else "**missed**"))


def test():
    say = "the sitting's timers "
    nobody, there = say + "kept unsaid for up to 120 s: the gate closed (nobody)", say + "kept unsaid for up to 120 s: the gate closed (open)"
    on, anew = say + "goes on: the gate opened again within 120 s", say + "wiped: the gate opened again on another face than the one it was kept for"
    carried = say + "goes on: the gate opened again within 4 s on a new passing id in the same place (f7 to f9, 800 ms)"

    def counted(lines, ends=(None, None), shape="{at}.250000 lamp pai-seen[{run}]: pai-seen: {line}\n", files=1):
        with tempfile.TemporaryDirectory(prefix="sittings-test-") as folder:
            names = [pathlib.Path(folder) / f"journal-{n}" for n in range(files)]
            for name in names:
                name.write_text("".join(shape.format(at=1_798_110_000 + at, run=run, line=line) for at, run, line in lines))
            return {how: n for how, n in count(names, ends).items() if n}

    day = [(0, 5, nobody), (3, 5, on), (9, 5, "gate open"), (10, 5, nobody), (11, 5, carried), (20, 5, nobody), (24, 5, anew + " (by the world it is somebody else)")]
    is_day = {"runs of the program": 1, "went on": 2, "begun anew": 1}
    assert counted(day) == is_day
    assert counted(day, files=2) == is_day, "the same journal twice is one"
    assert counted(day[::-1]) == is_day, "newest first"
    assert counted(day, (1_798_110_000, 1_798_110_015)) == {"runs of the program": 1, "went on": 2}, "a window"
    assert counted([*day, (30, 5, nobody), (40, 6, on)]) == {**is_day, "runs of the program": 2, "left open as the program ended": 1, "without its beginning": 1}, "begun anew"
    assert counted([*day, (30, 5, there), (31, 5, on), (40, 5, there), (41, 5, say + "wiped: somebody else is there now (by the world it is somebody else)"),
                    (50, 5, nobody), (170, 5, say + "wiped: the gate stayed closed 120 s (nobody)"), (180, 5, say + "wiped at once (stood up)")]) == {
        **is_day, "with no empty chair before it": 1, "handed on": 1, "nobody came": 1, "ended at once": 1}, "none of these is an opening"
    assert counted([*day, (30, 5, "posture's window goes on: the gate opened again within 120 s")]) == is_day, "posture's own line"
    for lines, shape in ((day, "Dec 29 10:00:0{at} lamp pai-seen[{run}]: pai-seen: {line}\n"), ([(0, 5, say + "goes its way")], None)):
        try:
            counted(lines, **({"shape": shape} if shape else {}))
        except SystemExit as no:
            assert str(no).startswith("No count"), no
        else:
            raise AssertionError("counted what it can't read")
    print("test: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    if not args.files:
        ask.error("a journal, please")
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() if at else None for at in (args.since, args.to)]
    show(count(args.files, ends))


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)  # why there's no count belongs in the print, and not only beside it
        raise
