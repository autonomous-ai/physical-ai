#!/usr/bin/env python3
"""Who sat at the lamp in an ordinary hour stands in a list, as A, B, C. Did the lamp's world know who was back, and who had left? Nobody is asked to do anything for it.
The list comes from whoever was in the room, or from readers of what the lamp's looks say of that hour. No picture is needed and none is kept.

    python3 -B -I who_sat_there.py --day YYYY-MM-DD --list LIST [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I who_sat_there.py --test

LIST, a line for each time somebody was there, in any order; `#` begins a remark:
    08:31:10 08:44:52 A          from, until, who
    08:40:05 08:52:30 B 0.7      and where in the lamp's own picture their face was, 0 left to 1 right; only needed while others are in view
A letter is the same person all through the list, and no name. FILE is the record with `humans/faces/tracked` and `world/state` whole.

What the world says is read as in `changed_seats.py`: the face's number and those it had before (`people[].face`), a name on both sides before the numbers. Judged by the last word within
ten seconds of their coming, held against the last word of every time before.
- they were there before: right if it's tied to one of their own times, and to nobody else's
- they're new in the list: right if it's tied to no time before
- left out of the share, and shown: several faces in view and no place given, or none within a fifth of the picture of it; no face told; no word on any time of theirs before
**Who has left,** from the ends in the same list:
- each time: is their number among those gone out of view (`signals.gone`) within ten seconds of their going? Only of who had a number
- the last one out, and nobody for 90 s: does the world say by then that nobody is there (`here.someone`)? It waits 20 s and then 60 s by its own design. Its bar is 9 of 10, of ten and more
- beside it, without a bar: times somebody sat there and it said nobody did, from ten seconds after they came
A list whose ends are only good to the minute can't say the first of these, so it has no bar either.

Only counts are printed: no letter, no time, no number of a face.

Bar, set on 30 December before any list: 9 of 10 of at least twenty judged, and of those who came back as well as of those who were new; at least ten of those who came back, as one shows nothing. Of whoever was there before the list begins nobody
knows, so begin it with an empty desk.
"""
import argparse, collections, contextlib, datetime, importlib.util, io, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("changed_seats", HERE / "changed_seats.py")
seats = importlib.util.module_from_spec(spec)
spec.loader.exec_module(seats)
ws, Word = seats.ws, seats.Word
SETTLED_MS, OLD_MS, BESIDE = seats.SETTLED_MS, seats.OLD_MS, 0.2
EMPTY_MS, HOLE_MS, BACK = 90_000, 2_000, 10
HERE_NOW, GONE = re.compile(r'"here"\s*:\s*(?=\{)'), re.compile(r'"gone"\s*:\s*(?=\[)')
Time = collections.namedtuple("Time", "start end who where")
KINDS = ("right", "wrong: not known again", "wrong: taken for somebody else", "several in view, and no telling which", "no face told", "no word on their times before")


def whole(text):
    """Of a word of the world: its people, whether somebody is there, and the numbers of those gone out of view."""
    part = lambda which, none: ws.DECODE(text, which.search(text).end())[0] if which.search(text) else none
    gone = [{one["n"], *(one.get("was") or [])} for one in part(GONE, [])]
    return part(ws.PEOPLE, []), part(HERE_NOW, {}).get("someone"), gone


ws.people = whole       # `messages` gives what this makes of the world's words


def read(text, day):
    clock = lambda at: int(datetime.datetime.fromisoformat(f"{day}T{at}").replace(tzinfo=ws.ZONE).timestamp() * 1000)
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        cells = line.split("#")[0].split()
        if not cells:
            continue
        try:
            start, end, who = clock(cells[0]), clock(cells[1]), cells[2]
            where = float(cells[3]) if len(cells) > 3 else None
        except (ValueError, IndexError):
            sys.exit(f"No count: line {n} of the list can't be read.")
        if end <= start or (where is not None and not 0 <= where <= 1):
            sys.exit(f"No count: line {n} of the list ends before it begins, or lies outside of the picture.")
        out.append(Time(start, end, who, where))
    for who in {one.who for one in out}:
        mine = sorted(one for one in out if one.who == who)
        if any(a.end > b.start for a, b in zip(mine, mine[1:])):
            sys.exit("No count: one person is there twice at once in the list.")
    return sorted(out)


def told(names, start, stop):
    """Each word of the world: when, and of each face in the picture where it is and what the world says of it."""
    rows, broken = [], 0
    for name in names:
        last = 0
        for at, topic, body in ws.messages(name):
            broken += topic is None and start <= last <= stop
            last = at or last
            if topic in (ws.FACES, ws.WORLD) and start <= at <= stop:
                rows.append((at, topic == ws.WORLD, body))
    if broken:
        sys.exit(f"No count: {broken} lines of the record can't be read.")
    out, states, look, looked = [], [], {}, 0
    for at, world, body in sorted(rows, key=lambda row: row[:2]):
        if not world:
            look, looked = {face["id"]: (face["xmin"] + face["xmax"]) / 2 for face in body.get("faces") or []}, at
            continue
        body, someone, gone = body
        states.append((at, someone, gone))
        here = []
        for one in body if at - looked <= OLD_MS else []:
            face = one.get("face") if isinstance(one, dict) else None
            seen = [look[name] for name in (face or {}).get("ids") or [] if name in look]
            if seen:
                here.append((seen[-1], Word(face["n"], frozenset([face["n"], *(face.get("was") or [])]), one.get("person") or None)))
        out.append((at, here))
    return out, states


def word(said, start, end, where):
    """The last word on them between the two: a `Word`, "several" or none."""
    last = None
    for at, here in said:
        if not start <= at <= end or not here:
            continue
        if where is None:
            last = here[0][1] if len(here) == 1 else last or "several"
        else:
            far, _, one = min((abs(x - where), n, one) for n, (x, one) in enumerate(here))
            last = one if far <= BESIDE else last or "several"
    return last


def count(times, said):
    kinds, before = collections.Counter(), []
    for one in times:
        now = word(said, one.start, min(one.start + SETTLED_MS, one.end), one.where)
        earlier = [(who, was) for end, who, was in before if end <= one.start]
        # Somebody still sitting there is a second person in view: tied to them is wrong as well.
        others = [was for end, who, was in before if who != one.who and isinstance(was, Word)]
        mine = [was for who, was in earlier if who == one.who]
        back = bool(mine)
        tied = lambda was: seats.judged(True, now, was) == seats.RIGHT
        if not isinstance(now, Word):
            kind = KINDS[3] if now else KINDS[4]
        elif any(map(tied, others)):
            kind = KINDS[2]
        elif back and not any(isinstance(was, Word) for was in mine):
            kind = KINDS[5]
        else:
            kind = KINDS[0] if not back or any(tied(was) for was in mine if isinstance(was, Word)) else KINDS[1]
        kinds[back, kind] += 1
        before.append((one.end, one.who, word(said, one.start, one.end, one.where)))
    return kinds


def left(times, said, states):
    """Of those who went: [told as gone, of how many], [nobody there by then, of how many times the room was empty], and times it said nobody while somebody sat there."""
    gone, empty, wrongly = [0, 0], [0, 0], 0
    for one in times:
        near = [state for state in states if one.end <= state[0] <= one.end + EMPTY_MS]
        was = word(said, one.start, one.end, one.where)
        if isinstance(was, Word) and near:
            gone[0] += any(was.numbers & numbers for at, _, all_gone in near if at <= one.end + SETTLED_MS for numbers in all_gone)
            gone[1] += 1
        # Where the record ends sooner nobody knows what it would have said by then.
        if near and near[-1][0] >= one.end + EMPTY_MS - HOLE_MS and not any(other.start < one.end + EMPTY_MS and other.end > one.end or other.end == one.end and other > one for other in times):
            empty[0] += near[-1][1] is False
            empty[1] += 1
        wrongly += any(someone is False for at, someone, _ in states if one.start + SETTLED_MS <= at <= one.end)
    return gone, empty, wrongly


def show_left(gone, empty, wrongly, n):
    print("\n**Who has left**\n\n| | |\n|---|---:|")
    print(f"| told as gone within 10 s | {gone[0]} of {gone[1]} |\n| the last one out: nobody there by 90 s | {empty[0]} of {empty[1]} |\n| it said nobody was there while they were | {wrongly} of {n} |")
    print(f"\n- 9 of 10 empty rooms known, of ten and more: {'too few, no verdict' if empty[1] < 10 else 'held' if empty[0] * 10 >= empty[1] * 9 else '**missed**'}")


def show(kinds, people):
    print(f"**An ordinary hour: {sum(kinds.values())} times somebody was there, {people} people. Does the lamp's world know who is back?**\n")
    print("| | back again | new in the list |\n|---|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | {kinds[True, kind]} | {kinds[False, kind]} |")
    share, every = {}, 0
    for back in (True, False):
        right, judged = kinds[back, KINDS[0]], sum(kinds[back, kind] for kind in KINDS[:3])
        share[back], every = (right, judged), every + judged
    print("\n- right: " + ", ".join(f"{share[back][0]} of {share[back][1]} {name}" for back, name in ((True, "who were back"), (False, "who were new"))))
    held = all(right * 10 >= judged * 9 for right, judged in share.values())
    none = share[True][1] < BACK or not share[False][1]
    print(f"- 9 of 10 in both, over twenty and more, ten who were back among them: {'too few, no verdict' if every < 20 or none else 'held' if held else '**missed**'}")


def test():
    day = "2026-12-29"
    zero = int(datetime.datetime(2026, 12, 29, 9, tzinfo=ws.ZONE).timestamp() * 1000)
    stamp = lambda second: datetime.datetime.fromtimestamp(zero / 1000 + second, ws.ZONE).strftime("%H:%M:%S")

    def play(*visits, blind=False, places=True, slow=20, leaves=None):
        """Each visit: from, until (seconds), who, where, the face's number, those it had before, its name to the world."""
        rows, text = [], "# made up\n"
        for start, end, who, where, *_ in visits:
            text += f"{stamp(start)} {stamp(end)} {who}{f' {where}' if places else ''}\n"
        for half in range(2 * (max(one[1] for one in visits) + (5 if leaves is None else 120))):
            here = [(n, one) for n, one in enumerate(visits) if one[0] <= half / 2 < one[1]]
            at = zero + half * 500
            rows.append({"at": at, "t": ws.FACES, "b": {"faces": [{"id": f"f{n}", "xmin": one[3] - 0.05, "xmax": one[3] + 0.05, "ymin": 0.2, "ymax": 0.5} for n, one in here]}})
            people = [{"track": f"f{n}", "ids": [f"f{n}"], **({} if blind else {"face": {"n": one[4], "ids": [f"f{n}"], "was": one[5]}}), **({"person": one[6]} if len(one) > 6 else {})} for n, one in here]
            seen = [one for one in visits if one[0] <= half / 2 and half / 2 < one[1] + slow]
            gone = [{"n": one[4], "was": one[5], "last_us": 1} for one in visits if one[1] + 1 <= half / 2] if leaves != "never" else []
            rows.append({"at": at + 50, "t": ws.WORLD, "b": {"now": 1, "people": people, "here": {"someone": bool(seen), "since_us": 1}, "signals": {"gone": gone}}})
        with tempfile.TemporaryDirectory(prefix="who-sat-there-test-") as folder:
            name = pathlib.Path(folder) / "record"
            name.write_text("".join(json.dumps(row) + "\n" for row in rows))
            times, (said, states) = read(text, day), told([str(name)], zero - 1_000, zero + 10**7)
        if leaves:
            return left(times, said, states)
        kinds = count(times, said)
        return {(("back" if back else "new"), KINDS.index(kind)): n for (back, kind), n in kinds.items()}

    a, b = (0, 60, "A", 0.3, 1, []), (30, 90, "B", 0.7, 2, [])
    assert play(a, b, (100, 130, "A", 0.3, 3, [1])) == {("new", 0): 2, ("back", 0): 1}, "known again, two side by side"
    assert play(a, b, (100, 130, "A", 0.3, 3, [])) == {("new", 0): 2, ("back", 1): 1}, "not known again"
    assert play(a, b, (100, 130, "A", 0.3, 3, [2])) == {("new", 0): 2, ("back", 2): 1}, "taken for the other"
    assert play(a, b, (100, 130, "A", 0.3, 3, [1, 2])) == {("new", 0): 2, ("back", 2): 1}, "taken for both"
    assert play(a, (70, 90, "B", 0.3, 2, [1])) == {("new", 0): 1, ("new", 2): 1}, "somebody new taken for who was there"
    assert play(a, (30, 90, "B", 0.7, 2, [1])) == {("new", 0): 1, ("new", 2): 1}, "and for who still is"
    assert play(a, b, places=False) == {("new", 0): 1, ("new", 3): 1}, "two in view, and nobody said where"
    assert play(a, (70, 90, "A", 0.3, 1, []), blind=True) == {("new", 4): 1, ("back", 4): 1}
    assert play((*a, "p1"), (70, 90, "A", 0.3, 9, [], "p1")) == {("new", 0): 1, ("back", 0): 1}, "by name, with a new number"
    assert play((*a, "p1"), (70, 90, "B", 0.3, 9, [1], "p2")) == {("new", 0): 2}, "a name beats a number"
    for wrong in ("09:00:10 09:00:05 A", "09:00:10 A", "09:00:00 09:01:00 A\n09:00:30 09:02:00 A", "09:00:00 09:01:00 A 3"):
        try:
            read(wrong, day)
        except SystemExit as no:
            assert str(no).startswith("No count"), no
        else:
            raise AssertionError(f"took a wrong list: {wrong}")
    assert play(a, b, leaves="yes") == ([2, 2], [1, 1], 0), "one goes, then the last one"
    states = [(at, at < 80_000, []) for at in range(0, 200_000, 500)]
    alone = [Time(0, 60_000, "A", None)]
    assert left(alone, [], states)[1] == [1, 1] and left(alone, [], states[:136])[1] == [0, 0], "a record that ends 8 s after they went says nothing"
    for back, verdict in ((1, "too few"), (10, "held")):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            show(collections.Counter({(False, KINDS[0]): 19, (True, KINDS[0]): back}), 19)
        assert verdict in out.getvalue().splitlines()[-1], (back, out.getvalue())
    assert play(a, b, leaves="never") == ([0, 2], [1, 1], 0), "nobody is told as gone"
    assert play(a, slow=100, leaves="yes") == ([1, 1], [0, 1], 0), "somebody still there after 90 s"
    assert play(a, (100, 130, "A", 0.3, 1, []), leaves="yes")[1] == [1, 1], "back within 90 s, so the room wasn't empty for long enough"
    assert play((0, 60, "A", 0.3, 1, []), slow=-30, leaves="yes")[2] == 1, "said to have left while they sit there"
    for right, wrong, says in ((19, 1, "held"), (17, 3, "missed"), (5, 0, "too few")):
        with contextlib.redirect_stdout(io.StringIO()) as said:
            show(collections.Counter({(True, KINDS[0]): right, (True, KINDS[1]): wrong, (False, KINDS[0]): 5}), 6)
        assert says in said.getvalue(), said.getvalue()
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--list", required=True)
    ask.add_argument("--from", dest="start", default="00:00")
    ask.add_argument("--to", dest="stop", default="23:59")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    clock = lambda at: int(datetime.datetime.fromisoformat(f"{args.day}T{at}").replace(tzinfo=ws.ZONE).timestamp() * 1000)
    start, stop = clock(args.start), clock(args.stop)
    times = [one for one in read(pathlib.Path(args.list).read_text(), args.day) if start <= one.start <= stop]
    if not times:
        sys.exit("No count: nobody in the list in that stretch.")
    said, states = told(args.files, times[0].start, max(one.end for one in times) + EMPTY_MS)
    if not said:
        sys.exit("No count: the record has no word of the world in that stretch.")
    show(count(times, said), len({one.who for one in times}))
    show_left(*left(times, said, states), len(times))


if __name__ == "__main__":
    try:
        main()
    except SystemExit as no:
        if isinstance(no.code, str):
            print(no.code)
        raise
