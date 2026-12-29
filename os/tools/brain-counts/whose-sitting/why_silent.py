#!/usr/bin/env python3
"""Why the eyes said nothing of whom a sitting began anew for: the day's sittings, joined to what `pai-eyes` wrote as each near face went.

    python3 -B -I why_silent.py --journal JOURNAL [--journal ...] [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I why_silent.py --test

JOURNAL: `journalctl -u pai-eyes -o short-unix`, or `short-iso`, or `short-iso-precise`. FILE as in `whose_sitting.py`, with humans/faces/tracked, room/presence and world/state. The build has to have
`a6974186b4` in it ("... is gone: near for ... ms, prints ..."). The sittings are those by the lamp's own world of that day, with only somebody within reach
taking one (`ByReach` in `by_this_world.py`).

A passing id is given anew when the eyes begin again, so an id is joined to the first line of its name after it was last seen, within `GONE` of it. "Held
against" counts passing ids and not people, and "prints" counts poor ones too (Look-up).

What each cause would ask for, written before any run:
- no print of the one who is there: the eyes print too seldom or too late (`Ids::unprinted`)
- nobody to hold it against: the one before went without a print, so that is the one to print sooner
- 0.363 and more, and never told: known on the last look, so it has to be told of one who has just gone
- 0.30 to 0.36: the bar, or the prints are poor; to be looked at with pictures, never by moving the number to fit one day
- under 0.30, and still nothing said: **not** somebody else. Two printed twice each and that unlike are told as such in the next look (`Ids::unlike`). So one of the two had one print alone that counted, and one
  against one is wrong of the *same* person in 11 to 21 of 100 (Reviewer 5 on #13080, 29 Dec). With one print of who is there now: print again until it's answered. With more: the one before had only one, or
  the later ones were thrown out as contrary, which `prints` counts too
- no line at all: too far off for a print all the time, or near and the eyes began again
**Bar: one mend for 6 of 10 of them is built first. Four of the causes have the same one, print again until it is answered (`SELDOM`), so they are
taken together. But of those only the ones it would cure count for the bar (`curable`, Reviewer 5): whoever lacked a print was near for longer than their prints explain, as the nearest face is printed every
two seconds already. Who was there for a second, or in the dark, isn't cured by asking again. Has none that many, the row isn't to be had by the eyes alone.** Only counts are printed.
"""
import argparse, collections, datetime, importlib.util, json, pathlib, re  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ws = btw.ws

LINE = re.compile(r"^(\S+) .*?(f\d+) is gone: near for (\d+) ms, prints (\d+), held against (\d+), (?:most alike (-?[\d.]+)|nobody to be like), told (.+?)\s*$")
GONE = 60_000           # ms: the eyes write the line once they let go of the id, seconds after it was last seen
SAME, HOLD = 0.363, 0.30        # `who::SAME_PERSON`, `who::HOLD_LIKENESS`
WHY = ("no print of the one who is there", "a print, and nobody to hold it against", f"{SAME} and more, and never told", f"{HOLD:.2f} to {SAME}", f"under {HOLD:.2f}, printed once: can't be told",
       "told after all, of another than the one before", "no line, and near enough for one: the eyes began again, or it isn't written yet", f"under {HOLD:.2f}, printed oftener: the one before only once, or thrown out",
       "no line, and too far off for a print all the time")
SELDOM = (WHY[0], WHY[1], WHY[4], WHY[7])
AGAIN = 2_000           # ms: how often the nearest face is printed anyway
TALL = 0.10             # `SOMEONE_TALL`: under it a face gets no print and no line


def when(said):
    """The time in front of a line of the journal, in ms: `short-unix`, or `short-iso` and its precise form."""
    try:
        return int(float(said) * 1000)
    except ValueError:
        return int(datetime.datetime.strptime(said.replace(",", "."), "%Y-%m-%dT%H:%M:%S.%f%z" if "." in said else "%Y-%m-%dT%H:%M:%S%z").timestamp() * 1000)


def journal(names):
    """Of each passing id its lines: when it was written, and what stands in it."""
    found = {}
    for name in names:
        with open(name, errors="replace") as texts:
            for text in texts:
                if one := LINE.match(text):
                    at, face, near, prints, against, alike, told = one.groups()
                    found.setdefault(face, []).append({"at": when(at), "near": int(near), "prints": int(prints), "against": int(against),
                                                       "alike": float(alike) if alike else None, "told": told})
    for lines in found.values():
        lines.sort(key=lambda one: one["at"])
    return found


def cause(line, tall=TALL):
    """`tall`: the largest the face was while it was there."""
    if line is None:
        return WHY[6] if tall >= TALL else WHY[8]
    if line["told"] != "nothing":
        return WHY[5]
    if not line["prints"]:
        return WHY[0]
    if line["alike"] is None:
        return WHY[1]
    return WHY[2] if line["alike"] >= SAME else WHY[3] if line["alike"] >= HOLD else WHY[4] if line["prints"] == 1 else WHY[7]


def curable(why, now, before):
    """Whether asking again until it's answered would have brought the print that lacked. None where nobody can say: a near face of which the journal has no line, now or before."""
    if why == WHY[6]:
        return None
    lacks = now if why in (WHY[0], WHY[4]) else before if why in (WHY[1], WHY[7]) else None
    if lacks is None:
        return None if why in SELDOM else False
    # One with two prints and more had what it takes; `near` is how long they were large enough for one.
    return lacks["prints"] <= 1 and lacks["near"] >= AGAIN * (lacks["prints"] + 1)


def silent(rows, wrote):
    """The sittings begun anew of whom the eyes never said whether it is the same person: the cause of each, and how the two faces were seen."""
    way = btw.why(rows, btw.ByReach())[0]
    top, unlike = btw.one_person(rows)
    seen, high = {}, {}
    for at, topic, body in rows:
        if topic == ws.FACES:
            for face in body.get("faces") or []:
                seen.setdefault(face["id"], []).append(at)
                high.setdefault(face["id"], []).append((at, face["ymax"] - face["ymin"]))

    def line(name, at):
        """What was written as this face went, after it was seen at `at`: ids are given anew, so not a later one's."""
        last = at
        for look in seen.get(name, []):
            if look > last:
                if look - last > GONE:
                    break
                last = look
        return next((one for one in wrote.get(name, []) if last <= one["at"] <= last + GONE), None)
    found = []
    for one in way.anew:
        was, here = {top(name) for name in one["was_ids"]}, {top(name) for name in one["ids"]}
        if was & here or here and all(any((a, b) in unlike for b in was) for a in here):
            continue
        # Of several within reach the one of whom most is known: they are the likeliest to have been told.
        theirs = [had for name in one["ids"] if (had := line(name, one["at"]))]
        now = max(theirs, key=lambda had: (had["told"] != "nothing", had["alike"] if had["alike"] is not None else -2, had["prints"]), default=None)
        before = [had for name in one["was_ids"] if (had := next((had for had in wrote.get(name, []) if one["gone"] and abs(had["at"] - one["gone"]) <= GONE), None))]
        tall = max((face for name in one["ids"] for at, face in high.get(name, []) if abs(at - one["at"]) <= GONE), default=0)
        why, most = cause(now, tall), max(before, key=lambda had: had["prints"], default=None)
        found.append((why, now, most and most["prints"], curable(why, now, most), one["at"]))
    return len(way.anew), found


def show(anew, found):
    print(f"**{anew} sittings began anew for another number; of {len(found)} the eyes never said whether it was the same person**\n")
    print("| why | times | near for, in the middle | prints, in the middle | the one before had no print | not known of the one before |\n|---|---:|---:|---:|---:|---:|")
    for why in WHY:
        its = [(now, before) for said, now, before, *_ in found if said == why]
        if not its:
            continue
        lines = [now for now, _ in its if now]
        middle = lambda what: sorted(one[what] for one in lines)[len(lines) // 2] if lines else None  # noqa: E731
        near = "–" if middle("near") is None else f"{middle('near') / 1000:.1f} s"
        print(f"| {why} | {len(its)} | {near} | {'–' if middle('prints') is None else middle('prints')} | {sum(before == 0 for _, before in its)} | {sum(before is None for _, before in its)} |")
    if found:
        seldom = sum(said in SELDOM for said, *_ in found)
        print(f"\n- **printed too seldom, one of the two or both** (no print · nobody to hold it against · once · oftener, and the other once): {seldom} of {len(found)}")
        cured, unknown = [at for *_, by_it, at in found if by_it], sum(by_it is None for *_, by_it, _ in found)
        print(f"- **of these asking again would have brought the print that lacked: {len(cured)}** · not known of {unknown} · bar 6 in 10 of all {len(found)}: "
              + ("held" if len(cured) * 10 >= len(found) * 6 else "**can't be told**" if (len(cured) + unknown) * 10 >= len(found) * 6 else "**missed**"))
        hours = collections.Counter(datetime.datetime.fromtimestamp(at / 1000, ws.ZONE).hour for at in cured)
        print("- by the hour, as a long stay without a print in the evening is the dark and not this: " + (" · ".join(f"{hour}: {n}" for hour, n in sorted(hours.items())) or "none"))
    most = max(WHY, key=lambda why: sum(said == why for said, *_ in found))
    n = sum(said == most for said, *_ in found)
    if found:
        print(f"- the largest by itself: \"{most}\", {n} of {len(found)} · bar 6 in 10: {'held' if n * 10 >= len(found) * 6 else '**missed**'}")


def rows_of(names, ends):
    rows = []
    for name in names:
        for at, _, topic, body in btw.lines(name):
            if ends[0] is not None and at < ends[0] or ends[1] is not None and at > ends[1]:
                continue
            if topic == ws.WORLD:
                rows.append((at, topic, btw.whose(json.loads(body))))
            elif topic in (ws.FACES, ws.PRESENCE):
                rows.append((at, topic, json.loads(body)))
    # The day can lie there as one file a topic: put in order by the clock, or all faces come before all the world.
    return sorted(rows, key=lambda one: one[0])


def test():
    import tempfile
    head = "{}.250000 lamp pai-eyes[7]: pai-eyes: "
    with tempfile.NamedTemporaryFile("w", suffix=".log") as log:
        log.write(head.format(1010) + "f2 is gone: near for 8200 ms, prints 3, held against 5, most alike 0.33, told nothing\n")
        log.write(head.format(1011) + "f3 is gone: near for 0 ms, prints 0, held against 0, nobody to be like, told nothing\n")
        log.write(head.format(1012) + "f4 is gone: near for 10 ms, prints 1, held against 2, most alike -0.02, told somebody else\n" + "1013.1 lamp pai-eyes[7]: something else\n")
        log.flush()
        wrote = journal([log.name])
    assert wrote["f2"] == [{"at": 1_010_250, "near": 8200, "prints": 3, "against": 5, "alike": 0.33, "told": "nothing"}]
    assert when("1000.25") == when("1970-01-01T07:16:40.250000+0700") == 1_000_250 and when("1970-01-01T00:16:40+00:00") == 1_000_000
    assert wrote["f3"][0]["alike"] is None and wrote["f4"][0]["alike"] == -0.02 and wrote["f4"][0]["told"] == "somebody else" and len(wrote) == 3

    def line(**more):
        return {"at": 1_012_000, "near": 5000, "prints": 2, "against": 3, "alike": 0.1, "told": "nothing", **more}
    assert [cause(one) for one in (line(prints=0, alike=None), line(alike=None), line(alike=0.5), line(alike=0.363), line(alike=0.3), line(), line(told="here before"), None)] == \
        [WHY[0], WHY[1], WHY[2], WHY[2], WHY[3], WHY[7], WHY[5], WHY[6]]
    assert cause(line(prints=1)) == WHY[4] and cause(None, 0.09) == WHY[8]

    def play(wrote, looks, **eyes):
        rows = []
        for n, (ids, names) in enumerate(looks):
            at, whose = 1_000_000 + n * 1000, btw.Whose(names)
            whose.near = frozenset(names)
            faces = [{"id": name, "xmin": 0.4, "xmax": 0.5, "ymin": 0.3, "ymax": 0.5} for name in ids]
            rows += [(at, ws.PRESENCE, {"someone": bool(ids), "nobody_s": 0 if ids else 3}), (at + 1, ws.WORLD, whose), (at + 2, ws.FACES, {"faces": faces, **(eyes if ids else {})})]
        return silent(rows, wrote)
    looks = [(["f1"], {"f1": "a"})] * 2 + [([], {})] * 3 + [(["f2"], {"f2": "b"})] * 3
    first = {"f1": [line(at=1_004_000, prints=0)]}
    anew, found = play({**first, "f2": [line()]}, looks)
    assert anew == 1 and [(why, before, by_it) for why, _, before, by_it, _ in found] == [(WHY[7], 0, True)], found
    # The same name from an hour later, and from before it came, is another's.
    assert [why for why, *_ in play({"f2": [line(at=900_000), line(at=5_000_000)]}, looks)[1]] == [WHY[6]]
    assert play({}, looks, again={"f2": "f1"}) == (1, []) and play({}, looks, unlike={"f2": ["f1"]}) == (1, []), "the eyes had said it"
    with tempfile.TemporaryDirectory() as folder:
        # One file a topic, as the day of the 29th is written: the same as in one.
        rows = [(1_000_000 + n * 1000 + more, topic, body) for n, (ids, names) in enumerate(looks) for more, topic, body in (
            (0, ws.PRESENCE, {"someone": bool(ids), "nobody_s": 0 if ids else 3}),
            (1, ws.WORLD, {"people": [{"track": track, "ids": [name], "near": True} for name, track in names.items()]}),
            (2, ws.FACES, {"faces": [{"id": name, "xmin": 0.4, "xmax": 0.5, "ymin": 0.3, "ymax": 0.5} for name in ids]}))]
        for topic in (ws.FACES, ws.PRESENCE, ws.WORLD):
            (pathlib.Path(folder) / topic.replace("/", "-")).write_text("".join(json.dumps({"t": one, "at": at, "b": body}) + "\n" for at, one, body in rows if one == topic))
        read = rows_of([str(one) for one in sorted(pathlib.Path(folder).iterdir())], (None, None))
        assert [one[:2] for one in read] == [one[:2] for one in rows] and silent(read, {**first, "f2": [line()]}) == (anew, found), "in order by the clock"
    # Reviewer 5's: near for a second, asked as often as could be, two prints and more, and nobody knows.
    for why, now, before, by_it in ((WHY[0], line(prints=0, near=2000), None, True), (WHY[0], line(prints=0, near=1000), None, False), (WHY[4], line(prints=1, near=4000), None, True), (WHY[4], line(prints=1, near=3900), None, False),
                                    (WHY[1], line(), line(prints=0, near=9000), True), (WHY[1], line(), None, None), (WHY[7], line(prints=3), line(prints=1, near=5000), True), (WHY[7], line(prints=3), line(prints=4, near=60_000), False),
                                    (WHY[3], line(), line(), False), (WHY[8], None, None, False), (WHY[6], None, None, None)):
        assert curable(why, now, before) is by_it, (why, now, before)
    # Results' (#13080, 29 Dec): of ten five would be cured, and the journal lacks one near face. It may be the sixth.
    import contextlib, io  # noqa: E401
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        show(10, [(WHY[0], line(prints=0), None, True, 0)] * 5 + [(WHY[6], None, None, curable(WHY[6], None, None), 0)] + [(WHY[3], line(), 2, False, 0)] * 4)
    assert "not known of 1 · bar 6 in 10 of all 10: **can't be told**" in said.getvalue(), said.getvalue()
    show(anew, found)
    print("\ntest: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--journal", action="append", default=[])
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    wrote = journal(args.journal)
    lines = [one for its in wrote.values() for one in its if all((ends[0] is None or one["at"] >= ends[0], ends[1] is None or one["at"] <= ends[1]))]
    print(f"{len(lines)} faces gone in the journal: {sum(not one['prints'] for one in lines)} without a print, {sum(one['told'] != 'nothing' for one in lines)} of whom something was told\n")
    rows = rows_of(sorted(args.files, key=lambda name: next(btw.lines(name), (0,))[0]), ends)
    near = {face["id"] for _, topic, body in rows if topic == ws.FACES for face in body.get("faces") or [] if face["ymax"] - face["ymin"] >= TALL}
    if not lines:
        told = sum(1 for name in args.journal for _ in open(name, errors="replace"))
        # An hour in which nobody came near has no such line either, and then nothing is wrong.
        raise SystemExit(f"no line of a face that is gone, in {told} lines of the journal. On the bus {len(near)} faces were near: " + ("nobody came, so there is nothing to tell" if not near else "the wrong journal, or a build without them"))
    show(*silent(rows, wrote))


if __name__ == "__main__":
    main()
