#!/usr/bin/env python3
"""The quiet desk's plan leaves out 51 of 81 thoughts. What a thought wrote as `seeing:` was told to the next moment and then lost, and of 93 things the memory didn't know 74 stood only there (hear-m2, 8301925998 on #13470). So: what do the thoughts that are left out say of the room that no look around them says, and is it so?
Asks no model.

    python3 -B left_out.py --desk RECORD SINCE UNTIL --began "2027-01-02 04:05:12" --events EVENTS.json --sheet FOLDER
    python3 -B left_out.py --read KEY SHEET SHEET
    python3 -B left_out.py --test

The files are those of `one_small_thing.py`, and so are the thoughts that stay. `sheet.csv` has a row for each that is left out, and 12 of those that stay, by lot among them, for comparison; which is which stands in `key.csv` alone. Each row: the second of the film, what the lamp said to itself then (`seeing:` and
`the people:`), and every line a look wrote from a minute before to a minute after. **It is what the lamp saw of a free film, in its own words; it prints numbers alone.** Two readers, each alone, with the film beside it: one who knows that desk, and one who has only the film.

**Bars, set on 2 January, 14:44, before anybody has read a row:**
| of the thoughts left out | |
|---|---|
| both readers: it says something that no line of a look says, and it is so in the film | at most 1 in 4. *Else the plan takes something with it, and where a find waits it is asked "what do you see?" as well (the PM, 8301971496)* |
| both: and somebody who sat there would still want to know it an hour later | at most 2 |
Beside them, no bar: how often what it says there is not so, and the same for the 12 that stay."""
import argparse
import csv
import pathlib
import random
import re

import desk_alone as D
import one_small_thing as O
import turned_or_talking as T
import waits_for as W

AROUND_S, STAY = 60, 12
OUT, STAYS = "left out", "stays"
HEAD = ("row", "second of the film", "what the lamp said to itself", "what its looks wrote, a minute before and after", "does it say something of the room that none of these lines says? yes or no", "what", "is that so in the film? yes, no or can't tell",
        "would somebody who sat there still want to know it an hour later? yes or no")
PLACE = re.compile(r"^ *-? *(\d+) (s|min) ago[:,] (you looked[^\n]*)", re.M)


def looks(folder, since, until):
    """{(when, in the record's seconds): what a look wrote}, each once: its finds by the world's list, and by what the moments were told."""
    found, parts = {}, {}
    for row in T.M.rows(folder):
        for part in row.get("parts") or []:
            parts[part["is"]] = part["text"]
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "facts" and since <= row["at_ms"] < until:
            world = T.resolved(W.with_me.of(row, "words", "world") or {}, parts)
            for one in W.with_me.of(world, "happened", "entries") or []:
                if isinstance(one, dict) and one.get("kind") == "found" and one.get("found"):
                    found[one["found"]["what"]] = (row["at_ms"] - (row["at_us"] - one["at_us"]) / 1_000) / 1_000
    return sorted((at_s, what) for what, at_s in found.items())


def rows(thoughts, lines, began_s, film):
    """(second of the film, what it said to itself, the looks' lines, left out or not)."""
    begun = D.times(film)[0]
    stay = {id(min(thoughts, key=lambda one, at=at: abs(one[0] - began_s - at))) for at in begun}
    out = []
    for one in thoughts:
        at_s, messages, text = one
        if not began_s <= at_s < began_s + film["seconds"]:
            continue
        said = " · ".join(filter(None, (W.field(text, label) for label in ("seeing", "the people"))))
        near = [what for when, what in lines if abs(when - at_s) <= AROUND_S]
        # A first look at a place is no find: it stands in the moment that was told it.
        for other_s, others, _ in thoughts:
            for n, unit, what in PLACE.findall(others[-1]["content"]):
                when = other_s - int(n) * (60 if unit == "min" else 1)
                if abs(when - at_s) <= AROUND_S and not any(line in what for line in near) and what not in near:
                    near.append(what)
        out.append((round(at_s - began_s), said, near, STAYS if id(one) in stay else OUT))
    return out


def sheet(its, folder):
    left = [one for one in its if one[3] == OUT]
    stay = [one for one in its if one[3] == STAYS]
    lines = left + random.Random(13470).sample(stay, min(STAY, len(stay)))
    random.Random(13470).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", HEAD, [(n, second, said, "\n".join(near) or "nothing", "", "", "", "") for n, (second, said, near, _) in enumerate(lines)]), ("key.csv", ("row", "which"), [(n, one[3]) for n, one in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    some = sorted(len(one[2]) for one in left)
    print(f"{len(its)} thoughts in the film, {len(left)} left out, {len(stay)} stay. Lines of looks around one that is left out: {some[len(some) // 2]} in the middle, {some[0]} to {some[-1]}.\nThe sheet: {len(lines)} rows.")


def read(key, sheets):
    which = {row[0]: row[1] for row in key[1:]}
    answers = [{row[0]: (row[4].strip().lower(), row[6].strip().lower().replace("’", "'"), row[7].strip().lower()) for row in one[1:]} for one in sheets]
    if any(set(one) != set(which) or any(new not in ("yes", "no") or new == "yes" and (so not in ("yes", "no", "can't tell") or keeps not in ("yes", "no")) for new, so, keeps in one.values()) for one in answers):
        print("A sheet has rows missing, or an answer that isn't one of the words asked for.")
        return None
    print("| | rows | both: no look says it | … and it is so | … and one would still want to know it | either: it is not so |\n|---|---:|---:|---:|---:|---:|")
    held = None
    for name in (OUT, STAYS):
        its = [[one[row] for one in answers] for row, by in which.items() if by == name]
        new = [pair for pair in its if all(one[0] == "yes" for one in pair)]
        so = [pair for pair in new if all(one[1] == "yes" for one in pair)]
        keeps = [pair for pair in so if all(one[2] == "yes" for one in pair)]
        wrong = sum(any(one[0] == "yes" and one[1] == "no" for one in pair) for pair in its)
        print(f"| {name} | {len(its)} | {len(new)} | {len(so)} | {len(keeps)} | {wrong} |")
        if name == OUT:
            held = bool(its) and 4 * len(so) <= len(its) and len(keeps) <= 2
    print(f"\n**{'HELD: the plan takes next to nothing with it' if held else 'MISSED: where a find waits, it is asked what it sees as well'}**")
    return held


def test():
    import json
    import tempfile
    film = {"seconds": 2_280, "thoughts": [{"at": 28.0 * n, "long": 1.3, "again_min": 10} for n in range(80)], "finds": [{"at": 10.0 * n, "kind": "doing", "began": n % 3 == 0} for n in range(228)]}
    said = "seeing: they type {n}\nthe people: one, busy\nactions: none"
    told = "Events since the last moment:\n  - 5 s ago: you looked where you hadn't looked before: \"a shelf {n}\"\n"
    thoughts = [(1_000 + one["at"], [{"role": "user", "content": told.replace("{n}", str(n))}], said.replace("{n}", str(n))) for n, one in enumerate(film["thoughts"])]
    its = rows(thoughts, [(1_000 + 10 * n, f"line {n}") for n in range(228)], 1_000, film)
    left = [one for one in its if one[3] == OUT]
    assert len(its) == 80 and 50 <= len(left) <= 60 and its[10][0] == 280 and its[10][1] == "they type 10 · one, busy"
    assert "line 22" in its[10][2] and "line 34" in its[10][2] and "line 21" not in its[10][2] and any("a shelf 10" in line for line in its[10][2]) and not any("a shelf 20" in line for line in its[10][2])
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        found = {"kind": "found", "at_us": 4_000_000, "since_us": 1, "found": {"what": "holds a pen"}}
        (folder / "day.1.jsonl").write_text("\n".join(json.dumps({"by": "stream", "what": "facts", "id": f"t{n}", "at_ms": 100_000 + 10_000 * n, "at_us": 10_000_000 + 10_000_000 * n, "facts": {}, "words": {"world": {"happened": {"entries": [{"part": "p"}]}}}, "parts": [{"is": "p", "text": json.dumps(found)}]}) for n in range(3)) + "\n")
        assert looks(folder, 0, 10**9) == [(94.0, "holds a pen")], looks(folder, 0, 10**9)
        sheet(its, folder)
        key, blank = (list(csv.reader(open(folder / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
    assert len(blank) == len(left) + STAY + 1 and not any(cell in (OUT, STAYS) for row in blank for cell in row)

    def fill(new=0, keeps=0, wrong=0):
        out, n = [blank[0]], 0
        for row, (_, by) in zip(blank[1:], key[1:]):
            n += by == OUT
            yes = by == OUT and n <= new + wrong
            out.append([*row[:4], "yes" if yes else "no", "", ("yes" if n <= new else "no") if yes else "", ("yes" if n <= keeps else "no") if yes else ""])
        return out
    most = len(left) // 4
    assert read(key, [fill(most), fill(most)]) and not read(key, [fill(most + 1), fill(most + 1)]) and read(key, [fill(most + 9), fill(most)]) and not read(key, [fill(5, 3), fill(5, 3)]) and read(key, [fill(wrong=20), fill(wrong=20)]) and read(key, [blank, fill()]) is None
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--desk", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    for name in ("began", "events", "sheet"):
        given.add_argument(f"--{name}")
    given.add_argument("--read", nargs=3, metavar=("KEY", "SHEET", "SHEET"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.read:
        key, *sheets = (list(csv.reader(open(path, encoding="utf-8", newline=""))) for path in given.read)
        return read(key, sheets)
    film, thoughts, began_s = D.given_by(given)
    its = rows([one for one in thoughts if D.fits(one[1])], looks(given.desk[0], 1_000 * (began_s - 120), 1_000 * (began_s + film["seconds"] + 120)), began_s, film)
    sheet(its, given.sheet)
    return None


if __name__ == "__main__":
    main()
