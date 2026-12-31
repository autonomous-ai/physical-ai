#!/usr/bin/env python3
"""Could a spot in the room's memory say where a thing is, so that nobody asks "where is it"? By the thinking's own record of an hour; no model, numbers alone, no word printed.

    python3 -B -I named_before.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM
    python3 -B -I named_before.py --test

RECORD: the folder of the thinking's `day.*.jsonl`, packed or not; the hour before `--from` is read for its looks.

*Saves: "where a thing is", 91 an hour at 13:30 (#13392, 1 January, 1:18).* A thought says what its eyes are on: `attending: thing, the white cup`. Today a question of its own finds that in the picture. With the room's memory every new spot has one look, which names it. So is the thing a thought turns to one that a look of the last hour had named?

- **a find**: a look's `thing:` line (new, moved, changed) has it. Such a spot would carry its name.
- **only seen**: no find has it, but a look's `seen:` line does: the lamp has seen it, and no spot is its own.
- **neither**: no look said it.
Two readings: `strict`, all the words of the shorter name are in the longer; `loose`, one word in common. *One look at the whole picture today names at most a thing or two; a look at one spot names what is there. So `a find` is a floor.*

**Bars, set before the run,** of the things newly attended to: `a find` by `strict` in at least 80 of 100 → **a spot's name is enough, build on it.** `a find` and `only seen` together by `loose` in less than 70 of 100 → **it isn't: the thinking turns to things no look names,** and its question stays. Between them: no verdict. Fewer than 15 things: no verdict of that hour.
**What it can't see:** whether the name leads to the right one of two alike, and whether the thing still lies there."""
import argparse, collections, datetime, pathlib, re, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import finds_said_before as said  # noqa: E402

BEFORE, FEWEST, ENOUGH, AT_LEAST = 3_600_000, 15, 80, 70
LINE = re.compile(r"^\W*attending\W*?:\W*thing\b[\s,:-]*(.*?)[. ]*$", re.I | re.M)
HOW = ("a find", "only seen", "neither")


def read(all_rows, since, until):
    """([(ms, words of a look's finds, words of its `seen`)], [(ms, the thing's words)] of each thing newly attended to)"""
    looks, things, last = [], [], None
    for row in sorted((r for r in all_rows if r.get("what") == "answered" and since - BEFORE <= r.get("at_ms", 0) < until), key=lambda r: r["at_ms"]):
        name, at, text = str(row.get("id")), row["at_ms"], str((row.get("words") or {}).get("text") or "")
        if name.endswith("-look"):
            says = said.writes.split(text)
            looks.append((at, [thing for kind, thing in said.finds(says) if kind in ("new", "moved", "changed") and thing], said.words(says.get("seen", ("", ""))[1])))
        elif not re.search(r"-[a-z]+$", name) and (found := LINE.findall(text)):
            thing = said.words(found[-1])
            if thing and thing != last and at >= since:
                things.append((at, thing))
            last = thing
    return looks, things


def sort(looks, things, strict):
    out = collections.Counter()
    for at, thing in things:
        near = [look for look in looks if at - BEFORE <= look[0] <= at]
        if any(said.same(thing, one, strict) for _, finds, _ in near for one in finds):
            out["a find"] += 1
        else:
            out["only seen" if any(thing <= seen if strict else thing & seen for *_, seen in near) else "neither"] += 1
    return out


def show(looks, things, hours):
    print(f"{len(looks)} looks with the hour before · {len(things)} things newly attended to in {hours:.2f} h, {len({frozenset(t) for _, t in things})} different by their words")
    print("\n| of 100 | strict | loose |\n|---|---:|---:|")
    got = {strict: sort(looks, things, strict) for strict in (True, False)}
    share = lambda strict, *hows: 100 * sum(got[strict][how] for how in hows) / max(1, len(things))  # noqa: E731
    for how in HOW:
        print(f"| {how} | {share(True, how):.0f} | {share(False, how):.0f} |")
    word = "no verdict: too few things" if len(things) < FEWEST else "A SPOT'S NAME IS ENOUGH" if share(True, "a find") >= ENOUGH else "IT ISN'T ENOUGH: no look names them" if share(False, "a find", "only seen") < AT_LEAST else "no verdict: between the two bars"
    print(f"\n**{word}**")
    return word, got


def test():
    alpha = "abcdefghijklmnopqrst"
    name = lambda n: f"{alpha[n % 20]}{alpha[n // 20]}x{alpha[n % 7]}"  # noqa: E731

    def record(look, thought, many=20):
        out = []
        for n in range(many):
            out += [{"what": "answered", "id": f"r-{n}-look", "at_ms": 5_000_000 + n * 20_000, "words": {"text": look(n)}}, {"what": "answered", "id": f"r-{n}", "at_ms": 5_010_000 + n * 20_000, "words": {"text": thought(n)}}]
        return show(*read(out, 5_000_000, 10**12), 1)
    look = lambda n: f"changed: yes\nthing: new, a red {name(n)} on the left\nwho: no\ndoing: no\nseen: a desk with a {name(n + 50)}"  # noqa: E731
    word, got = record(look, lambda n: f"why: I look.\nattending: thing, the red {name(n)}.")
    assert word == "A SPOT'S NAME IS ENOUGH" and got[True]["a find"] == 20, got
    word, got = record(look, lambda n: f"attending: thing, {name(n + 50)}")
    assert word.startswith("no verdict: between") and got[True]["only seen"] == 20, got
    word, got = record(look, lambda n: f"attending: thing, {name(n + 150)}")
    assert word.startswith("IT ISN'T") and got[False]["neither"] == 20, got
    assert record(look, lambda n: f"attending: thing, the red {name(3)}")[0] == "no verdict: too few things", "the same one again is not new"
    assert record(look, lambda n: "attending: person, them")[0].startswith("no verdict: too few")
    assert not sort([(9, [{"cup"}], set())], [(5, {"cup"})], True)["a find"], "a look behind the thought names nothing for it"
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    for name in ("--day", "--from", "--to"):
        given.add_argument(name, dest=name.strip("-") + "_")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.record and given.day_ and given.from_ and given.to_):
        sys.exit("a record, --day, --from and --to are wanted")
    since, until = (int(datetime.datetime.strptime(f"{given.day_} {at}", "%Y-%m-%d %H:%M").replace(tzinfo=said.writes.ZONE).timestamp() * 1000) for at in (given.from_, given.to_))
    show(*read(said.writes.rows(given.record), since, until), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
