#!/usr/bin/env python3
"""Who sat down when the real lamp began a sitting anew, or let it go on: the same person or somebody else, by what its own eyes said of the two faces that day.

    python3 -B -I really_another.py --journal JOURNAL [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I really_another.py --test

JOURNAL is `pai-seen`'s, as in `sittings_on_the_lamp.py`: it says when, and that is the lamp's own doing, no replay. FILE is the record of the same hours with
`humans/faces/tracked` in it (`messages` of `whose_sitting.py` reads it): who was in the last look with a face before, who is in the first one after, and what
the eyes said of them at any time in the window, also long after the sitting had begun: `again` is the same person, `unlike` somebody else, both by their
prints. A passing id not seen for a minute is another visit, as the eyes let go of it then.

What it can't say: whether the eyes were right. Where they said nothing it stays open, and is no fault and no pass. With several faces in a look the sitting
may have been any one's: "the same" is only said where everybody who was in view before is in view again, and "somebody else" only where nobody is. Where some
of them are back it's open too. (Until 30 Dec one of them was enough for "the same", and a neighbour who stayed counted as a fault: 50 of 54 were such looks.)
A sitting that went on for somebody else and that the lamp itself put right while they sat there, as the world took the number back, is counted beside.
Only counts are printed: no passing id, no time of day, no word.

Bar, before any run, of at least 200 openings: wrong is begun anew for the same person, or gone on for somebody else. At most 1 in 10 wrong. With what is open
counted as right it's the least, with all of it as wrong the most: held if the most is within the bar, missed if the least is over it, else open. No verdict
where the journal names the two faces itself and this count had other ones in more than 1 in 10.
"""
import argparse, bisect, collections, contextlib, datetime, importlib.util, io, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent


def beside(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


lamp, ws = beside("sittings_on_the_lamp"), beside("whose_sitting")
ws.people = lambda text: {}      # the world's words aren't needed here, and reading them is most of the time
LET_GO_MS, NEAR = 60_000, 0.1
NAMED = re.compile(r"\((f\d+) to (f\d+) after ")
ON, ANEW = "went on", "begun anew"
SAME, OTHER, SOME, BOTH, OPEN, NONE = "the same person", "somebody else", "some of those before, not all", "the eyes said both", "the eyes never said", "no look with a face beside it"
KINDS = SAME, OTHER, SOME, BOTH, OPEN, NONE


def openings(names, ends):
    """(closed at, opened at, went on or begun anew, the two passing ids if the line names them, after how long it was put right), times in ms, as `sittings_on_the_lamp.count` counts them, one by one."""
    rows, found, run, kept, last = set(), [], None, None, None
    for name in names:
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (lamp.gzip.open if packed else open)(name, "rt", errors="replace") as lines:
            rows |= {(float(one[1]), n, one[2], one[3]) for n, one in enumerate(map(lamp.LINE.match, lines)) if one}
    seen = set()
    for at, _, program, said in sorted(rows, key=lambda row: row[:2]):
        if (at, program, said) in seen or ends[0] is not None and at < ends[0] or ends[1] is not None and at >= ends[1]:
            continue
        seen.add((at, program, said))
        if program != run:
            run, kept, last = program, None, None
        if closed := lamp.CLOSED.match(said):
            kept, last = (at, closed[1]), None
            continue
        how = next((how for begins, how in lamp.ENDS if said.startswith(begins)), None)
        if how in (ON, ANEW) and kept and kept[1] == "nobody":
            last = at * 1000
            named = NAMED.search(said)
            found.append((kept[0] * 1000, at * 1000, how, named and named.groups(), []))
        elif how in (ANEW, "handed on") and not kept and found and found[-1][2] == ON and not found[-1][4] and last == found[-1][1]:
            found[-1][4].append(at * 1000 - found[-1][1])      # nobody had left: the lamp took it back while they sat there
        kept = None
    return found


class Eyes:
    """Every look with a face, its passing ids told apart by their visit, and what was said of two of them."""
    def __init__(self, looks):
        self.at, self.faces, self.up, self.unlike, visit, last = [], [], {}, set(), collections.Counter(), {}
        for at, body in sorted(looks, key=lambda look: look[0]):
            here = {}
            for face in body.get("faces") or []:
                name = face["id"]
                if at - last.get(name, at) > LET_GO_MS:
                    visit[name] += 1
                last[name] = at
                here[name, visit[name]] = face["ymax"] - face["ymin"]
            for name, before in (body.get("again") or {}).items():
                a, b = self.top((name, visit[name])), self.top((before, visit[before]))
                if a != b:
                    self.up[a] = b
            for name, others in (body.get("unlike") or {}).items():
                self.unlike |= {((name, visit[name]), (other, visit[other])) for other in others}
            if here:
                self.at.append(at)
                self.faces.append(here)

    def top(self, name):
        while name in self.up:
            name = self.up[name]
        return name

    def settle(self):
        self.apart = {frozenset((self.top(a), self.top(b))) for a, b in self.unlike}

    def said(self, closed, opened):
        """What the eyes said of whoever was there last and is there now, how tall the new face is, whether there were several, and their passing ids."""
        was = bisect.bisect_right(self.at, closed) - 1
        # A sitting may wait for the world's number after somebody is back, so it's whoever is in view as it opens. The line comes a moment behind the look.
        here = bisect.bisect_right(self.at, opened + 50) - 1
        if was < 0 or closed - self.at[was] > LET_GO_MS or here <= was or opened - self.at[here] > 3_000:
            return NONE, 0, False, None
        old, new = self.faces[was], self.faces[here]
        tops, now = {self.top(name) for name in old}, {self.top(name) for name in new}
        apart = all(frozenset((a, b)) in self.apart for a in tops for b in now)
        clash = any(frozenset((top, top)) == one for one in self.apart for top in tops & now)
        what = BOTH if clash else SAME if tops <= now else SOME if tops & now else OTHER if apart else OPEN
        return what, max(new.values()), len(old) > 1 or len(new) > 1, ({name for name, _ in old}, {name for name, _ in new})


def table(found, eyes):
    eyes.settle()
    rows = collections.defaultdict(collections.Counter)
    for closed, opened, how, named, righted in found:
        what, tall, several, ids = eyes.said(closed, opened)
        if named:
            rows["named", "in all"]["all"] += 1
            rows["named", "found"]["all"] += bool(ids) and named[0] in ids[0] and named[1] in ids[1]
        rows[how, what].update({"all": 1, "near": tall >= NEAR, "several": several, "quick": opened - closed <= 10_000, "righted": bool(righted), "soon": bool(righted) and righted[0] <= 10_000})
    return rows


def show(rows):
    n = sum(row["all"] for (how, _), row in rows.items() if how != "named")
    if not n:
        sys.exit("No count: no sitting in the journal that somebody came back to.")
    print("**Who sat down, by the lamp's own journal and what its eyes said that day**\n")
    print("| the lamp | who it was | times | new face near enough to be read | several faces in a look | open again within 10 s | put right by the lamp while they sat | within 10 s |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for how in (ANEW, ON):
        for what in KINDS:
            row = rows[how, what]
            print(f"| {how} | {what} | {row['all']} | {row['near']:d} | {row['several']:d} | {row['quick']:d} | {row['righted']:d} | {row['soon']:d} |")
    told = sum(rows[ANEW, what]["all"] for what in (SAME, OTHER))
    print(f"\n- of the {sum(rows[ANEW, what]['all'] for what in KINDS)} begun anew the eyes said it of {told}: "
          f"{rows[ANEW, SAME]['all']} the same person, {rows[ANEW, OTHER]['all']} somebody else")
    least = rows[ANEW, SAME]["all"] + rows[ON, OTHER]["all"]
    unsure = sum(rows[how, what]["all"] for how in (ANEW, ON) for what in (SOME, BOTH, OPEN, NONE))
    most = least + unsure
    print(f"- wrong, of {n}: at least {least} ({100 * least / n:.1f} of 100), at most {most} ({100 * most / n:.1f} of 100); open: {unsure}")
    named, right = rows["named", "in all"]["all"], rows["named", "found"]["all"]
    print(f"- where the journal names both faces itself, this count had the same two: {right} of {named}")
    if right * 10 < named * 9:
        print("- **no verdict: under 9 in 10 of those, so the looks and the journal aren't matched here**")
        return
    verdict = f"too few, {n}" if n < lamp.ENOUGH else "held" if most * 10 <= n else "**missed**" if least * 10 > n else "open, the eyes said too little"
    print(f"- at most 1 in 10 wrong, of at least {lamp.ENOUGH}: {verdict}")


def test():
    zero, say = 1_798_110_000, "the sitting's timers "
    closing = say + "kept unsaid for up to 120 s: the gate closed (nobody)"
    ends = {ON: say + "goes on: the gate opened again within 120 s", ANEW: say + "wiped: the gate opened again on another face than the one it was kept for (f1 to f2 after 5000 ms, over 4 s)"}

    taken = say + "wiped: the gate opened again on another face than the one it was kept for (the world took their number back)"

    def play(before, after, how, closed=3, opened=8, later=(), back=None, **eyes):
        def look(at, names, **more):
            return {"at": (zero + at) * 1000, "t": ws.FACES, "b": {"faces": [{"id": name, "xmin": 0.4, "xmax": 0.5, "ymin": 0.3, "ymax": 0.5} for name in names], **more}}
        looks = [look(0, before), look(1, before), look(2, []), look(opened - 1, after), look(opened, after, **eyes), look(opened + 2, []), *(look(*one) for one in later)]
        with tempfile.TemporaryDirectory(prefix="really-another-test-") as folder:
            journal, record = pathlib.Path(folder) / "journal", pathlib.Path(folder) / "record"
            journal.write_text(f"{zero + closed}.500000 lamp pai-seen[5]: pai-seen: {closing}\n{zero + opened}.500000 lamp pai-seen[5]: pai-seen: {ends[how]}\n"
                               + (f"{zero + opened + back}.500000 lamp pai-seen[5]: pai-seen: {taken}\n" if back else ""))
            record.write_text("".join(ws.json.dumps(one) + "\n" for one in looks))
            rows = table(*read([journal], [record], (None, None)))
        assert how == ON or rows["named", "in all"]["all"] == 1 or back is not None
        if back:
            return [(key, row["righted"], row["soon"]) for key, row in rows.items() if key[0] != "named"]
        return {key: row["all"] for key, row in rows.items() if row["all"] and key[0] != "named"}
    a, b = ["f1"], ["f2"]
    assert play(a, a, ON) == {(ON, SAME): 1}
    assert play(a, b, ANEW, again={"f2": "f1"}) == {(ANEW, SAME): 1}, "begun anew for the same person"
    assert play(a, b, ANEW, unlike={"f2": ["f1"]}) == {(ANEW, OTHER): 1}
    assert play(a, b, ON, unlike={"f2": ["f1"]}) == {(ON, OTHER): 1}, "gone on for somebody else"
    assert play(a, b, ANEW) == {(ANEW, OPEN): 1}
    assert play(a, b, ON, back=4, unlike={"f2": ["f1"]}) == [((ON, OTHER), 1, 1)], "put right within ten seconds"
    assert play(a, b, ON, back=40, unlike={"f2": ["f1"]}) == [((ON, OTHER), 1, 0)]
    assert play(a, b, ANEW, again={"f2": "f1"}, unlike={"f2": ["f1"]}) == {(ANEW, BOTH): 1}
    assert play(["f1", "f3"], ["f3"], ANEW) == {(ANEW, SOME): 1}, "a neighbour who stayed is no fault"
    assert play(["f1", "f3"], ["f3"], ON) == {(ON, SOME): 1}
    assert play(["f1"], ["f1", "f3"], ANEW) == {(ANEW, SAME): 1}, "whoever was there is there"
    assert play(["f1", "f3"], b, ANEW, unlike={"f2": ["f1"]}) == {(ANEW, OPEN): 1}, "it may have been the other of the two"
    assert play(["f1", "f3"], b, ANEW, unlike={"f2": ["f1", "f3"]}) == {(ANEW, OTHER): 1}
    assert play([], b, ANEW) == {(ANEW, NONE): 1}
    assert play(a, b, ANEW, later=[(12, ["f9"]), (13, ["f9"])]) == {(ANEW, OPEN): 1}
    rows = collections.defaultdict(collections.Counter, {(ON, SAME): collections.Counter(all=300), ("named", "in all"): collections.Counter(all=10), ("named", "found"): collections.Counter(all=8)})
    with contextlib.redirect_stdout(io.StringIO()) as said:
        show(rows)
    assert "no verdict" in said.getvalue() and "held" not in said.getvalue()
    # An id that comes back after more than a minute is another face, and what is said of that one says nothing of this.
    late = Eyes([(0, {"faces": [{"id": "f1", "ymin": 0, "ymax": 0.2}]}), (90_000, {"faces": [{"id": "f1", "ymin": 0, "ymax": 0.2}]})])
    assert len({name for look in late.faces for name in look}) == 2
    for wrong, open_, n, verdict in ((5, 5, 200, "held"), (30, 0, 200, "**missed**"), (10, 30, 200, "open, the eyes said too little"), (0, 0, 100, "too few, 100")):
        rows = collections.defaultdict(collections.Counter, {(ANEW, SAME): collections.Counter(all=wrong), (ANEW, OPEN): collections.Counter(all=open_),
                                                             (ON, SAME): collections.Counter(all=n - wrong - open_)})
        with contextlib.redirect_stdout(io.StringIO()) as said:
            show(rows)
        assert said.getvalue().rstrip().endswith(f": {verdict}"), said.getvalue()
    print("test: green")


def read(journals, files, ends):
    found, counted = openings(journals, ends), lamp.count(journals, ends)
    if (sum(one[2] == ON for one in found), sum(one[2] == ANEW for one in found)) != (counted[ON], counted[ANEW]):
        sys.exit("No count: the openings here aren't those of `sittings_on_the_lamp.py`.")
    looks, broken = [], 0
    # A minute and more on both sides: the look before, and the eyes' word that came late.
    start, stop = ends[0] and (ends[0] - 120) * 1000, ends[1] and (ends[1] + 120) * 1000
    for name in files:
        for at, topic, body in ws.messages(name):
            broken += topic is None
            if topic == ws.FACES and (start is None or at >= start) and (stop is None or at <= stop):
                looks.append((at, body))
    if broken:
        sys.exit(f"No count: {broken} lines of the record can't be read.")
    if not looks:
        sys.exit("No count: no look of the eyes in this window.")
    return found, Eyes(looks)


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--journal", action="append", required=True)
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() if at else None for at in (args.since, args.to)]
    show(table(*read(args.journal, args.files, ends)))


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)
        raise
