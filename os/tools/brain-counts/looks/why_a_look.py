#!/usr/bin/env python3
"""Why was the small look asked, and was it worth it? By the day's record alone: since 632587d768 each look's row says which cells of its picture were another (`events`: "differs N", "cells ROW,COLUMN …"; since 3b6f1c7438 also "still ROW,COLUMN …", those that lie still, "laid RIGHT,DOWN" and "brighter N"; on heads with "at once" "own light" and "head rolled"),
and its answer whether anything had changed. 206 looks an hour among people, 114 of them "changed: no" (31 December, #13331, 8246635975).

    python3 -B why_a_look.py --day FOLDER --from "2026-12-31 17:00" --to "2026-12-31 18:10" [--bus BUS]
    python3 -B why_a_look.py --test

FOLDER: the thinking's `day.*.jsonl`; BUS: world/state of that time, for whether anybody was there. Plain, gzip or xz. Prints numbers and places in the picture, nothing of what was in it.

**1. What the looks were for:** no older picture · somebody turned to it · another picture, by how many cells · asked once more, or its picture couldn't be read (no "differs" in its row).
**2. What the "no" have in common:** nothing lies still, one cell alone, nobody there, its own light, its head: for each how many "no" it would spare and how many "yes" it would lose.
**3. The restless places:** a cell that was another at a "no" is known to be restless there. Had a look been left out when all its cells were restless, how many fewer, and which "yes" lost? A "yes" begins the list anew (`since yes`), or
the list stays the hour (`all`). *A look left out would have changed the ones behind it, which this can't play: it's a bound, not the number.*

**Bar, the PM's for every question to our Qwen (8247088539, 31 December, 14:01), before any such record:** of the looks a rule leaves out *none* held something new. One is one too many; the print names each, by its minute and second into the
time asked for, and somebody on the Mac the record is on reads what it said. Something new is `changed: yes`; that the thinking had been told of it already this can't see, so it counts against the rule. Under thirty "yes" no verdict: then a 0 says little."""
import argparse, bisect, collections, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "with-me"))
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
SIZES = ((1, "one cell"), (4, "2 to 4"), (20, "5 to 20"), (96, "21 to 96"), (192, "over half"))


def ms(text):
    return datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000


def looks(folder, since, until):
    """[{at, new, cells: set or None, own, rolled, changed: True, False or None}]"""
    found = {}
    for row in with_me.rows(folder):
        name, what, facts = str(row.get("id")), row.get("what"), row.get("facts") or {}
        if not name.endswith("-look") or not isinstance(row.get("at_ms"), (int, float)):
            continue
        if what == "asked" and since <= row["at_ms"] < until:
            events = [str(one) for one in facts.get("events") or []]
            cells = next((one[6:].split() for one in events if one.startswith("cells ")), None)
            found[name] = {"at": row["at_ms"], "new": facts.get("new"), "cells": None if cells is None else {tuple(map(int, one.split(","))) for one in cells}, "still": next((len(one[6:].split()) for one in events if one.startswith("still ")), None), "own": "own light" in events, "rolled": "head rolled" in events, "changed": None}
        elif what == "answered" and name in found and facts.get("ended") == "whole":
            said = re.findall(r"^\W*changed\W*?: *\W*(yes|no)\b", with_me.of(row, "words", "text") or "", re.I | re.M)
            found[name]["changed"] = said[0].lower() == "yes" if said else None
    return sorted(found.values(), key=lambda one: one["at"])


def somebody(path):
    """[(ms, somebody here)]"""
    out = []
    for raw in with_me.lines(path):
        if b'"world/state"' in raw[:600]:
            try:
                row = json.loads(raw)
                out.append((row["at"], bool(row["b"]["here"]["someone"])))
            except (ValueError, KeyError, TypeError):
                continue
    return sorted(out)


def restless(others, forgets):
    """The looks that would have been left out."""
    known, left = set(), []
    for one in others:
        if one["cells"] <= known:
            left.append(one)
        if not one["changed"]:
            known |= one["cells"]
        elif forgets:
            known = set()
    return left


def verdict(lost, yes):
    return "out, loses something" if lost else "no verdict, under thirty \"yes\"" if yes < 30 else "**0 LOST**"


def count(its, here=None, since=0):
    """Prints the three tables, gives {rule: (spared, lost, verdict)}."""
    others = [one for one in its if one["cells"] is not None and one["changed"] is not None]
    no, yes = sum(not one["changed"] for one in others), sum(one["changed"] for one in others)
    print(f"{len(its)} looks\n\n| asked as | looks | changed: yes | no | no word |\n|---|---:|---:|---:|---:|")

    def row(name, some):
        said = collections.Counter(one["changed"] for one in some)
        print(f"| {name} | {len(some)} | {said[True]} | {said[False]} | {said[None]} |")
    row("no older picture", [one for one in its if one["new"] == "never seen"])
    row("somebody turned to it", [one for one in its if one["new"] == "turned"])
    row("another, asked once more or not to be compared", [one for one in its if one["new"] == "another" and one["cells"] is None])
    least = 0
    for most, name in SIZES:
        row(f"another picture, {name}", [one for one in its if one["cells"] is not None and least < len(one["cells"]) <= most])
        least = most
    facts = {"nothing that differs lies still": lambda one: one["still"] == 0, "its own light was another": lambda one: one["own"], "its head had rolled": lambda one: one["rolled"], "one cell alone": lambda one: len(one["cells"]) == 1, "up to 4 cells": lambda one: len(one["cells"]) <= 4}
    if here:
        times = [at for at, _ in here]
        there = lambda one: (n := bisect.bisect_right(times, one["at"])) and here[n - 1][1]  # noqa: E731
        facts["nobody there by the senses"] = lambda one: not there(one)
    out = {}
    for name, is_so in facts.items():
        out[name] = [one for one in others if is_so(one)]
    out["all its cells restless, since yes"], out["all its cells restless, all"] = restless(others, True), restless(others, False)
    print(f'\n| left out where … | of {no} "no" | of {yes} "yes", must be 0 | | which, minutes and seconds in |\n|---|---:|---:|---|---|')
    into = lambda one: f'{int(one["at"] - since) // 60_000}:{int(one["at"] - since) // 1000 % 60:02}'  # noqa: E731
    for name, left in out.items():
        news = [one for one in left if one["changed"]]
        out[name] = len(left) - len(news), len(news), verdict(len(news), yes)
        print(f"| {name} | {out[name][0]} | {out[name][1]} | {out[name][2]} | {' · '.join(map(into, news[:12]))}{' …' if len(news) > 12 else ''} |")
    often = collections.Counter(cell for one in others if not one["changed"] for cell in one["cells"])
    if no:
        print('\nthe cells most often another at a "no", row,column: ' + " · ".join(f"{r},{c} {n * 100 // no} of 100" for (r, c), n in often.most_common(8)))
    return out


def test():
    def look(n, cells, changed, new="another", **more):
        return {"at": n * 10_000, "new": new, "cells": None if cells is None else set(cells), "still": None, "own": False, "rolled": False, "changed": changed, **more}
    screen, lamp = {(2, 3), (2, 4)}, {(8, 8)}
    its = [look(0, screen, False), look(1, screen, False), look(2, {(2, 3)}, False), look(3, screen | lamp, True), look(4, {(2, 3)}, False), look(5, {(2, 3)}, True)]
    said = lambda left: [one["changed"] for one in left]  # noqa: E731
    assert said(restless(its, True)) == [False, False, True] and said(restless(its, False)) == [False, False, False, True]
    assert verdict(0, 30) == "**0 LOST**" and verdict(1, 400).startswith("out") and verdict(1, 5).startswith("out") and verdict(0, 29).startswith("no verdict")
    with tempfile.TemporaryDirectory() as made:
        rows = []
        for n, (events, new, text) in enumerate([(["differs 3", "cells 9,2 9,3", "still ", "laid 1,0", "brighter 0", "own light"], "another", "changed: no\nseen:"), ([], "never seen", "seen: a desk"), (["differs 1", "cells 0,15", "still 0,15"], "another", "**changed:** yes\nwho: came"), ([], "another", "changed: no"),
                                                 (["differs 1", "cells 0,15"], "another", None)]):
            rows.append({"id": f"r-{n}-look", "what": "asked", "at_ms": ms("2026-12-31 17:01") + n * 10_000, "facts": {"events": events, "new": new}})
            if text:
                rows.append({"id": f"r-{n}-look", "what": "answered", "at_ms": ms("2026-12-31 17:01") + n * 10_000 + 900, "facts": {"ended": "whole"}, "words": {"text": text}})
        rows += [{"id": "r-9-look", "what": "asked", "at_ms": ms("2026-12-31 19:00"), "facts": {"new": "another"}}, {"id": "r-8", "what": "asked", "at_ms": ms("2026-12-31 17:02"), "facts": {"new": "looked"}}]
        pathlib.Path(made, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n")
        pathlib.Path(made, "bus.jsonl").write_text("\n".join(json.dumps({"t": "world/state", "at": ms("2026-12-31 17:01") + at, "b": {"here": {"someone": yes}}}) for at, yes in ((-5_000, False), (15_000, True))) + "\n")
        got = looks(made, ms("2026-12-31 17:00"), ms("2026-12-31 18:10"))
        assert [one["changed"] for one in got] == [False, None, True, False, None] and got[0]["cells"] == {(9, 2), (9, 3)} and got[0]["own"] and got[1]["cells"] is None, got
        told = count(got, somebody(pathlib.Path(made, "bus.jsonl")))
        assert told["nobody there by the senses"][:2] == (1, 0) and told["its own light was another"][:2] == (1, 0) and told["one cell alone"][:2] == (0, 1) and told["nothing that differs lies still"][:2] == (1, 0), told
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--day")
    given.add_argument("--from", dest="since")
    given.add_argument("--to")
    given.add_argument("--bus")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.day and given.since and given.to):
        sys.exit(__doc__)
    its = looks(given.day, ms(given.since), ms(given.to))
    if not any(one["cells"] is not None for one in its):
        sys.exit(f"{len(its)} looks, and none says which cells were another: a build before 632587d768?")
    return count(its, somebody(given.bus) if given.bus else None, ms(given.since))


if __name__ == "__main__":
    main()
