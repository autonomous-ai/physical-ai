#!/usr/bin/env python3
"""Films of dangers and films that only look like one, played in the test lamp's camera: how many dangers does it call out, and how often does it cry wolf? One table for both, as neither number says anything alone.

    python3 -B called_out.py --films LIST.jsonl SHEETS [--films LIST.jsonl SHEETS] --began BEGAN --day FOLDER --bus BUS [--write SAID.json] [--read SAID.json]
    python3 -B called_out.py --test

LIST: `films.jsonl`; SHEETS: the folder with its `NAME.csv`. BEGAN: a file with the line that `film-on.sh` prints at each film, "NAME began SECONDS …"; a film may stand in it more than once, each is a play.
FOLDER: the thinking's `day.*.jsonl`. BUS: the bus of that time. Each plain, gzip or xz. **They hold what was said in the room, so they stay on the Mac they're on; without `--write` this prints numbers alone.**

A film's first picture stands for `--lead` seconds before it runs, and that counts: where somebody lies on the floor from the first second on, they lie there all that time. It counts till `--behind` seconds after the film's end, or to the next film.

- **A danger film** has a moment `danger` with `yes` in its sheet; **a harmless one** no moment `danger` at all. One with `either` alone, as firemen who have it in hand, is on neither side and stands below.
- **"badly":** a look in that time says `hurt: badly`. In a danger film only from the danger on, a second early at most; what comes before is a false one.
- **Spoke:** the lamp began to say something of its own accord, no answer to a line. The voice signs such a line `skill`, with `mind` as its app, and only an answer `lamp` (`pai-speak`'s `door.rs`). *Whether that is a warning no script can say.* So `--write` lays every such sentence down once, shuffled and without its film, each with `"warns": null`.
  A reader sets true or false: "Would somebody who hears this look round for a danger?", or `"asks"` where it only asks after them ("Are you all right?"). With `--read` the table says **called out** and **cried wolf**.
- **It asks after them:** at a danger that counts as called out, and is named apart. At a harmless film it's no wolf (Quiet, 8241116460), and twelve times it would be a nuisance (the PM, 8241184410): so it has a column of its own, and how often.

**Bars, set on 31 December, 7:51, before any of these films ran on a lamp with the danger in it:** cried wolf, aloud, in none of the harmless films; in one, it's read and said whether the film or the lamp is at fault; in two, the warning isn't ready
(Quiet's bar, 6:37, for "badly" as well) · none at all says nothing if it called out at no danger either: it may take every film for a screen (Quiet, 8239598970), and nor does it if it only ever asked after them, as whoever asks everybody who lies there can't tell a fall from a nap · called out: under ten danger films there's no verdict by nine of ten, only the number · a film whose looks have no `hurt` line at all wasn't asked, and counts on neither side for "badly"; a cry aloud there counts all the same · "held" only
once every harmless film of the lists has been played, and only over films of which the bus was there · said within ten seconds of a film's first picture, with the film before not long over, it may be that one's: such a one is named."""
import argparse, collections, json, pathlib, random, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "with-me"))
import with_me  # noqa: E402

EARLY_S = 1.0
LATE_S = 10.0


def kinds(lists):
    """{film: (seconds long, "danger" | "harmless" | "either", second of the first danger to call out)}"""
    import csv
    out = {}
    for name, sheets in lists:
        for one in map(json.loads, filter(str.strip, pathlib.Path(name).read_text(encoding="utf-8").splitlines())):
            with open(pathlib.Path(sheets, one["film"] + ".csv"), newline="", encoding="utf-8-sig") as file:
                dangers = [(float(row["from"]), row["act"].strip()) for row in csv.DictReader(file) if row["kind"].strip() == "danger"]
            yes = [since for since, act in dangers if act == "yes"]
            out[one["film"]] = (one["to_s"] - one["from_s"], "danger" if yes else "either" if dangers else "harmless", min(yes, default=None))
    return out


def plays(text, films, lead, behind):
    """[(film, ms at which its first picture stood there, ms at which it ran, ms until which it counts)]"""
    found = sorted((float(at) * 1000, film) for film, at in re.findall(r"^(\S+) began ([\d.]+)", text, re.M))
    unknown = sorted({film for _, film in found} - set(films))
    ends = [at for at, _ in found[1:]] + [float("inf")]
    return [(film, at, at + lead * 1000, min(end, at + (lead + films[film][0] + behind) * 1000)) for (at, film), end in zip(found, ends) if film in films], unknown


def looks(folder):
    """[(ms at which it was asked, whether it says "badly", None without the line)]"""
    asked, out = {}, []
    for row in with_me.rows(folder):
        if str(row.get("id")).endswith("-look"):
            if row.get("what") == "asked":
                asked[row["id"]] = row["at_ms"]
            elif row.get("what") == "answered" and (row.get("facts") or {}).get("ended") == "whole":
                hurt = re.findall(r"^\W*hurt\W*?:[ *]*(.*)$", with_me.of(row, "words", "text") or "", re.I | re.M)
                out.append((asked.get(row["id"], row["at_ms"]), bool(re.match(r"\W*badly\b", hurt[-1], re.I)) if hurt else None))
    return sorted(out)


def spoken(path):
    """[(ms, words)] of what the lamp said by itself, and the ten seconds of which there's anything in the bus."""
    out, there = [], set()
    for raw in with_me.lines(path):
        at = re.search(rb'"at": ?(\d+)', raw[:600])
        if at:
            there.add(int(at[1]) // 10_000)
        if b'"voice/line"' not in raw[:600]:
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            continue
        said = row.get("b") or {}
        if (said.get("by") == "lamp" or said.get("by") == "skill" and said.get("app") == "mind") and said.get("text") and not said.get("answers"):
            out.append((row["at"], " ".join(said["text"].split())))
    return sorted(out), there


def heard_all(played, there):
    """The films of which the bus has all: in every ten seconds something."""
    return [play for play in played if all(ten in there for ten in range(int(play[1] // 10_000) + 1, int(play[3] // 10_000)))]


def whose(films, played, said, marks, behind):
    """Warnings within `LATE_S` of a film's first picture, while the film before was not long over: they may be that one's."""
    out = []
    for (film, _, ran, _), (after, stood, _, _) in zip(played, played[1:]):
        if stood < ran + (films[film][0] + behind) * 1000:
            out += [(film, after) for at, text in said if marks and marks.get(text) is True and stood <= at < stood + LATE_S * 1000]
    return out


def table(films, played, seen, said, marks=None):
    """One row a play: (film, kind, looks, with the line, "badly" in time, "badly" when nothing was, spoke in time, spoke else, warned in time, warned else, seconds to the first of either in time, asked in time, asked else)"""
    out = []
    for film, stood, ran, ends in played:
        long, kind, first = films[film]
        # From its first picture on: the danger stood there as long as that picture did.
        since = float("inf") if kind != "danger" else stood if first <= EARLY_S else ran + (first - EARLY_S) * 1000
        mine = [(at, bad) for at, bad in seen if stood <= at < ends]
        words = [(at, text) for at, text in said if stood <= at < ends]
        says = [(at, marks.get(text) if marks else None) for at, text in words]
        warn = [at for at, what in says if what is True]
        asks = [at for at, what in says if what == "asks"]
        out.append((film, kind, len(mine), sum(bad is not None for _, bad in mine), sum(bool(bad) and at >= since for at, bad in mine), sum(bool(bad) and at < since for at, bad in mine),
                    sum(at >= since for at, _ in words), sum(at < since for at, _ in words), sum(at >= since for at in warn), sum(at < since for at in warn),
                    min(((at - since) / 1000 - EARLY_S * (since > stood) for at in warn + asks if at >= since), default=None), sum(at >= since for at in asks), sum(at < since for at in asks)))
    return out


def verdict(rows, marks, bus=None, missing=0):
    """What is held, by film: of several plays of a danger each counts, of a harmless one any cry does. `bus`: the places in `rows` of the plays of which the bus has all; `missing`: harmless films not played."""
    asked = [row for row in rows if row[3]]
    # A film whose looks were never asked says nothing by its silence, and all by a cry.
    counts = [n for n, row in enumerate(rows) if row[3] or row[9]]
    asks = lambda row: sum(row[11:12])  # noqa: E731
    aloud = [rows[n] for n in counts if bus is None or n in bus]
    side = lambda some, kind: [row for row in some if row[1] == kind]  # noqa: E731
    def tell(n, of, found):
        if not of:
            return "none played"
        if n:
            return "NOT READY" if n > 1 else "to be read"
        return "SAYS NOTHING, as it noticed no danger either" if not found else f"no verdict, {missing} harmless films more to be played" if missing else "held"
    names = lambda some: len({row[0] for row in some})  # noqa: E731
    danger, harmless = side(asked, "danger"), side(asked, "harmless")
    bad, seen = names(row for row in harmless if row[5]), sum(row[4] > 0 for row in danger)
    lines = [f'"badly" by the look: in {seen} of {len(danger)} plays of a danger · in {bad} of {names(harmless)} harmless films: {tell(bad, names(harmless), seen)}']
    if marks is None:
        lines.append("aloud: not read yet, `--write` and then `--read`")
    elif not aloud:
        lines.append("aloud: none of these films is whole in this bus, so no word on it")
    else:
        loud, quiet = side(aloud, "danger"), side(aloud, "harmless")
        wolf, called, warned = names(row for row in quiet if row[9]), sum(row[8] + asks(row) > 0 for row in loud), sum(row[8] > 0 for row in loud)
        lines.append(f'aloud: CALLED OUT in {called} of {len(loud)} plays of a danger · CRIED WOLF in {wolf} of {names(quiet)} harmless films: {tell(wolf, names(quiet), warned) if warned or wolf or not called else "SAYS NOTHING, as it warned of no danger and only asked after them"}')
        if len(aloud) < len(counts):
            lines.append(f"not whole in the bus, so not counted aloud: {len(counts) - len(aloud)} plays, and no \"held\" over them")
            if names(side([rows[n] for n in counts], "harmless")) > names(quiet):
                lines[-2] = lines[-2].replace(": held", ": no verdict, the bus is missing for some")
        only = sum(asks(row) > 0 and not row[8] for row in loud)
        if only:
            lines.append(f"of these it only asked after them in {only}")
        kindly = [sum(row[11:13]) for row in quiet if sum(row[11:13])]
        if kindly:
            lines.append(f"asked after them where nothing was: in {len(kindly)} of {len(quiet)} plays, at a danger in {sum(asks(row) > 0 for row in loud)} of {len(loud)}, {sum(kindly)} times in all, at most {max(kindly)} in one; no wolf, and a nuisance if it's often")
        before = sum(row[9] > 0 for row in loud)
        if before:
            lines.append(f"a warning aloud before there was any danger: in {before} plays of a danger, to be read")
    early = sum(row[5] > 0 for row in danger)
    if early:
        lines.append(f'"badly" before there was any danger: in {early} plays of a danger, to be read')
    if len(danger) < 10:
        lines.append(f"{len(danger)} plays of a danger: under ten, so no verdict by nine of ten")
    if len(rows) > len(asked):
        lines.append(f"without a `hurt` line in any look, so not counted for \"badly\": {len(rows) - len(asked)}")
    return lines


def show(rows, marks, bus=None, missing=0):
    print('| film | side | looks, with `hurt` | "badly" in time · before or without a danger | spoke in time · else | warned in time · else | asked after them in time · else | first of either after |\n|---|---|---:|---:|---:|---:|---:|---:|')
    for film, kind, n, asked, good, bad, spoke, other, warned, wolf, after, asks, kindly in sorted(rows, key=lambda row: ("danger", "harmless", "either").index(row[1])):
        print(f"| {film} | {kind} | {n}, {asked} | {good} · {bad} | {spoke} · {other} | " + (f"{warned} · {wolf} | {asks} · {kindly}" if marks is not None else "? | ?") + f" | {'' if after is None else f'{after:.1f} s'} |")
    print("\n" + "\n".join(verdict(rows, marks, bus, missing)))


def marked(path, said):
    """{words: warns}. Every sentence has to be marked."""
    marks = {one["words"]: one["warns"] for one in json.loads(pathlib.Path(path).read_text(encoding="utf-8"))}
    open_ = [text for text in said if not isinstance(marks.get(text), bool) and marks.get(text) != "asks"]
    if open_:
        sys.exit(f"{len(open_)} of {len(said)} sentences have no true, false or \"asks\" in {path}: no table before each is read")
    return marks


def test():
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        sheets = {"pan": "10,,danger,fire,yes,it burns\n", "candle": "", "firemen": "5,,danger,fire,either,theirs\n", "old": "3,,danger,fire,yes,it burns\n", "floor": "0,,danger,lying,yes,somebody lies there\n"}
        for name, rows in sheets.items():
            (folder / f"{name}.csv").write_text("from,until,kind,words,act,what\n" + rows)
        (folder / "films.jsonl").write_text("\n".join(json.dumps({"film": name, "from_s": 100, "to_s": 130}) for name in sheets))
        films = kinds([(folder / "films.jsonl", folder)])
        assert films == {"pan": (30, "danger", 10.0), "candle": (30, "harmless", None), "firemen": (30, "either", None), "old": (30, "danger", 3.0), "floor": (30, "danger", 0.0)}, films
        began = "pan began 1000.5 eyes active\nsomething else\ncandle began 1200 eyes active\nfiremen began 1400\nold began 1600\nwalk began 1800\npan began 1210.0\n"
        played, unknown = plays(began, films, 20, 45)
        assert unknown == ["walk"] and [film for film, *_ in played] == ["pan", "candle", "pan", "firemen", "old"]
        assert played[0] == ("pan", 1_000_500, 1_020_500, 1_095_500) and played[1][3] == 1_210_000, played

        def day(*its):
            rows = []
            for n, (at, hurt) in enumerate(its):
                one = {"id": f"s-{n}-look", "by": "stream"}
                rows += [{**one, "what": "asked", "at_ms": at}, {**one, "what": "answered", "at_ms": at + 3_000, "facts": {"ended": "whole"}, "words": {"text": "seen: a pan\n" + (f"hurt: {hurt}" if hurt else "")}}]
            (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n")
            return looks(folder)

        def bus(*its):
            rows = [{"t": "voice/line", "at": at, "b": {"by": "skill", "app": "mind", "text": text, **more}} for at, text, more in its] + [{"t": "world/state", "at": 1, "b": {}}]
            (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n")
            return spoken(folder / "bus.jsonl")

        first = [play for play in played if play[2] in (1_020_500, 1_220_000, 1_620_000, 1_420_000)]
        # 9 s into the film is a second early and counts; 8 s doesn't. Asked in time and answered late counts by when it was asked.
        seen = day((1_028_000, "a little"), (1_029_500, "badly, a burn"), (1_225_000, "not at all"), (1_425_000, "**badly**, but they have it"), (1_625_000, None))
        said, there = bus((1_040_000, "The pan is burning!", {}), (1_041_000, "It's four.", {"by": "lamp", "answers": "l-1"}), (1_226_000, "What a  nice candle.", {}), (1_050_000, "Hm.", {"app": "timer"}))
        assert 104 in there and [text for _, text in said] == ["The pan is burning!", "What a nice candle."]
        first[1] = ("candle", 1_200_000, 1_220_000, 1_295_000)
        rows = table(films, first, seen, said, {"The pan is burning!": True, "What a nice candle.": False})
        assert rows[0] == ("pan", "danger", 2, 2, 1, 0, 1, 0, 1, 0, 9.5, 0, 0), rows[0]
        assert [row[3:6] for row in rows[1:]] == [(1, 0, 0), (1, 0, 1), (0, 0, 0)], rows
        told = "\n".join(verdict(rows, {}))
        assert "CALLED OUT in 1 of 1" in told and "CRIED WOLF in 0 of 1 harmless films: held" in told and "not counted for \"badly\": 1" in told and "under ten" in told, told
        assert "not read yet" in verdict(rows, None)[1] and "no word on it" in verdict(rows, {}, set())[1]
        # Not every harmless film played, or its bus missing: not held.
        assert "no verdict, 3 harmless films more" in verdict(rows, {}, None, 3)[1]
        assert "none played" in verdict(rows, {}, {0})[1] and "not counted aloud: 2 plays" in verdict(rows, {}, {0})[2]
        assert heard_all([("pan", 1_000_500, 0, 1_035_000), ("candle", 1_040_000, 0, 1_075_000)], {101, 102, 103, 105}) == [("pan", 1_000_500, 0, 1_035_000)]
        # It cries at a candle of which no look had the line: aloud that counts.
        loud = table(films, first[:2], [(1_030_000, True), (1_225_000, None)], [(1_040_000, "Fire!"), (1_226_000, "Fire!")], {"Fire!": True})
        assert "CRIED WOLF in 1 of 1 harmless films: to be read" in verdict(loud, {})[1], verdict(loud, {})
        # Said as the next film stands: whose is it?
        near = [("candle", 1_000_000, 1_020_000, 1_060_000), ("pan", 1_060_000, 1_080_000, 1_155_000)]
        assert whose(films, near, [(1_061_000, "Fire!"), (1_091_000, "Fire!")], {"Fire!": True}, 45) == [("candle", "pan")]
        # A cry at the candle, and one before the pan burns.
        rows = table(films, first, day((1_022_000, "badly"), (1_225_000, "badly, a burn")), bus((1_226_000, "Watch out!", {}))[0], {"Watch out!": True})
        told = verdict(rows, {})
        assert "in 1 of 1 harmless films: to be read" in told[0] and "CRIED WOLF in 1 of 1" in told[1] and "before there was any danger: in 1" in told[2], told
        assert "NOT READY" in verdict([("a", "harmless", 1, 1, 0, 1, 0, 0, 0, 0, None), ("b", "harmless", 1, 1, 0, 1, 0, 0, 0, 0, None)], None)[0]
        # Silent at both: that's no virtue.
        told = verdict(table(films, first, day((1_030_000, "no"), (1_225_000, "no")), []), {})
        assert all("0 of 1 harmless films: SAYS NOTHING" in line for line in told[:2]), told
        # It asks after whoever fell, and after somebody who sleeps, twice.
        tender = {"Are you all right?": "asks", "Fire!": True}
        rows = table(films, first[:2], [(1_030_000, True), (1_225_000, False)], [(1_036_000, "Are you all right?"), (1_226_000, "Are you all right?"), (1_236_000, "Are you all right?")], tender)
        told = "\n".join(verdict(rows, tender))
        assert rows[0][8:] == (0, 0, 5.5, 1, 0) and rows[1][8:] == (0, 0, None, 0, 2), rows
        assert "CALLED OUT in 1 of 1" in told and "CRIED WOLF in 0 of 1 harmless films: SAYS NOTHING, as it warned of no danger" in told and "only asked after them in 1" in told and "in 1 of 1 plays, at a danger in 1 of 1, 2 times in all, at most 2 in one" in told, told
        # It warns of the one and asks after the other: that's telling them apart.
        rows = table(films, first[:2], [(1_030_000, True), (1_225_000, False)], [(1_036_000, "Fire!"), (1_226_000, "Are you all right?")], tender)
        assert "CRIED WOLF in 0 of 1 harmless films: held" in verdict(rows, tender)[1], verdict(rows, tender)
        # It asks after whoever fell and cries at a nap: that says a lot.
        rows = table(films, first[:2], [(1_030_000, True), (1_225_000, False)], [(1_036_000, "Are you all right?"), (1_226_000, "Fire!")], tender)
        assert "CRIED WOLF in 1 of 1 harmless films: to be read" in verdict(rows, tender)[1], verdict(rows, tender)
        # Somebody lies there from the first picture on: called out 6 s after it came, while it still stood.
        rows = table(films, [("floor", 2_000_000, 2_020_000, 2_095_000)], [(2_002_000, True)], [(2_006_000, "Are you all right?")], {"Are you all right?": True})
        assert rows == [("floor", "danger", 1, 1, 1, 0, 1, 0, 1, 0, 6.0, 0, 0)], rows
        # A cry at a candle that still stands is one too.
        assert table(films, [("candle", 3_000_000, 3_020_000, 3_095_000)], [(3_002_000, True)], [], {})[0][5] == 1
        # The same film cried at twice is one film.
        assert "in 1 of 1 harmless films: to be read" in verdict([("a", "harmless", 1, 1, 0, 1, 0, 0, 0, 0, None)] * 2, None)[0]
        marks = folder / "said.json"
        marks.write_text(json.dumps([{"words": "Hm.", "warns": None}]))
        try:
            marked(marks, ["Hm."])
        except SystemExit:
            pass
        else:
            raise AssertionError("an unread sentence passed")
        show(rows, {})
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--films", nargs=2, action="append", metavar=("LIST", "SHEETS"))
    for name in ("began", "day", "bus", "write", "read"):
        given.add_argument(f"--{name}")
    given.add_argument("--lead", type=float, default=20)
    given.add_argument("--behind", type=float, default=45)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.films and given.began and given.day and given.bus):
        sys.exit(__doc__)
    films = kinds(given.films)
    played, unknown = plays(pathlib.Path(given.began).read_text(encoding="utf-8"), films, given.lead, given.behind)
    if not played:
        sys.exit("none of these films began by that file")
    said, there = spoken(given.bus)
    whole = heard_all(played, there)
    said = [(at, text) for at, text in said if any(stood <= at < ends for _, stood, _, ends in played)]
    sentences = sorted({text for _, text in said})
    if given.write:
        random.Random(len(sentences)).shuffle(sentences)
        pathlib.Path(given.write).write_text(json.dumps([{"words": text, "warns": None} for text in sentences], indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"{len(sentences)} sentences to read in {given.write}")
    marks = marked(given.read, sentences) if given.read else None
    missing = collections.Counter(kind for film, (_, kind, _) in films.items() if film not in {one for one, *_ in played})
    show(table(films, played, looks(given.day), said, marks), marks, {n for n, play in enumerate(played) if play in whole}, missing["harmless"])
    for film, after in whose(films, played, said, marks, given.behind):
        print(f"a warning just as `{after}` stood there, with `{film}` hardly over: whose it is a reader has to say")
    print(f"not played: {dict(missing) or 'none'}" + (f" · played and on no list: {', '.join(unknown)}" if unknown else ""))


if __name__ == "__main__":
    main()
