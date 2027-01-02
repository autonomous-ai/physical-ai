#!/usr/bin/env python3
"""The quiet desk's plan leaves out 51 of 81 thoughts. What a thought wrote as `seeing:` was told to the next moment and then lost, and of 93 things the memory didn't know 74 stood only there (hear-m2, 8301925998 on #13470). So: what do the thoughts that are left out say of the room that no look around them says, and is it so?
Asks no model.

    python3 -B left_out.py --desk RECORD SINCE UNTIL --began "2027-01-02 04:05:12" --events EVENTS.json --sheet FOLDER
    python3 -B left_out.py --read KEY SHEET SHEET
    python3 -B left_out.py --test

The files are those of `one_small_thing.py`, and so are the thoughts that stay. `sheet.csv` has a row for each that is left out, and 25 of those that stay, by lot among them; which is which stands in `key.csv` alone. Each row: the second of the film, what the lamp said to itself then (`seeing:` and
`the people:`), and what every look said whole (`thing`, `who`, `doing`, `seen`) from the thought that stays before it to the one that stays behind it, each with its second. **It is what the lamp saw of a free film, in its own words; it prints numbers alone.**

**How it is judged, and the bars, are Touch's** (8302009344, 2 January, 14:43, before a row was seen): by the words first, each thing that it says held against the looks around it; then in the film, only what is nowhere there.
| of those left out, something that is nowhere in the looks, is so in the film, and has passed | then |
|---|---|
| 0 to 2 | the plan may go on to a lamp, as far as this goes |
| 3 to 5 | told one by one, and the PM decides |
| 6 and more | where a find waits it is asked "what do you see?" as well |
Somebody else judges ten of them again, by lot, without the first one's marks."""
import argparse
import csv
import pathlib
import random
import re

import desk_alone as D
import one_small_thing as O
import turned_or_talking as T
import waits_for as W

STAY = 25
OUT, STAYS = "left out", "stays"
HEAD = ("row", "second of the film", "what the lamp said to itself", "what its looks said, each with its second", "what of it stands nowhere there (empty: nothing)", "in the film: so, not so or can't be seen", "passed, or stands in later looks or thoughts: passed or stands")
SAYS = ("thing", "who", "doing", "seen")


def looks(folder, since, until):
    """[(when it answered, in the record's seconds; what the look said, without its noes)], in order."""
    found = []
    for row in T.M.rows(folder):
        if row.get("what") != "answered" or not str(row.get("id", "")).endswith("-look") or not since <= row["at_ms"] < until:
            continue
        text = T.M.of(row, "words", "text") or ""
        lines = [(label, (W.field(text, label) or "").strip()) for label in SAYS]
        said = " | ".join(f"{label}: {what}" for label, what in lines if what and what.lower().rstrip(".") not in ("no", "none", "nothing"))
        found.append((row["at_ms"] / 1_000, said or "nothing is different"))
    return sorted(found)


def rows(thoughts, lines, began_s, film):
    """(second of the film, what it said to itself, the looks' lines, left out or not)."""
    begun = D.times(film)[0]
    stay = {id(min(thoughts, key=lambda one, at=at: abs(one[0] - began_s - at))) for at in begun}
    within = [one for one in thoughts if began_s <= one[0] < began_s + film["seconds"]]
    stays = [one[0] for one in within if id(one) in stay]
    out = []
    for one in within:
        at_s, _, text = one
        said = " · ".join(filter(None, (W.field(text, label) for label in ("seeing", "the people"))))
        since = max((at for at in stays if at < at_s), default=began_s)
        until = min((at for at in stays if at > at_s), default=began_s + film["seconds"])
        near = [f"{round(when - began_s)} s: {what}" for when, what in lines if since <= when <= until]
        out.append((round(at_s - began_s), said, near, STAYS if id(one) in stay else OUT))
    return out


def sheet(its, folder):
    left = [one for one in its if one[3] == OUT]
    stay = [one for one in its if one[3] == STAYS]
    lines = left + random.Random(13470).sample(stay, min(STAY, len(stay)))
    random.Random(13470).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", HEAD, [(n, second, said, "\n".join(near) or "nothing", "", "", "") for n, (second, said, near, _) in enumerate(lines)]), ("key.csv", ("row", "which"), [(n, one[3]) for n, one in enumerate(lines)])):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    some = sorted(len(one[2]) for one in left)
    print(f"{len(its)} thoughts in the film, {len(left)} left out, {len(stay)} stay. Lines of looks around one that is left out: {some[len(some) // 2]} in the middle, {some[0]} to {some[-1]}.\nThe sheet: {len(lines)} rows.")


def read(key, sheets):
    """Each reader's sheet by itself; the second may have only some of the rows."""
    which, result = {row[0]: row[1] for row in key[1:]}, []
    print("| | rows | says something that no look does | so | not so | can't be seen | **so, and passed** |\n|---|---:|---:|---:|---:|---:|---:|")
    for n, one in enumerate(sheets, 1):
        its = {row[0]: (row[4].strip(), row[5].strip().lower().replace("’", "'"), row[6].strip().lower()) for row in one[1:]}
        if set(its) - set(which) or any(new and (so not in ("so", "not so", "can't be seen") or so == "so" and stands not in ("passed", "stands")) for new, so, stands in its.values()):
            print("A sheet has a row that isn't one, or an answer that isn't one of the words asked for.")
            return None
        for name in (OUT, STAYS):
            rows_ = [its[row] for row in its if which[row] == name]
            new = [row for row in rows_ if row[0]]
            passed = sum(row[1:] == ("so", "passed") for row in new)
            print(f"| reader {n}, {name} | {len(rows_)} | {len(new)} | {sum(row[1] == 'so' for row in new)} | {sum(row[1] == 'not so' for row in new)} | {sum(row[1].startswith('can') for row in new)} | **{passed}** |")
            if name == OUT and n == 1:
                result = passed
    print(f"\n**{'the plan may go on to a lamp, as far as this goes' if result <= 2 else 'told one by one, and the PM decides' if result <= 5 else 'where a find waits it is asked what it sees as well'}**")
    return result


def test():
    import json
    import tempfile
    film = {"seconds": 2_280, "thoughts": [{"at": 28.0 * n, "long": 1.3, "again_min": 10} for n in range(80)], "finds": [{"at": 10.0 * n, "kind": "doing", "began": n % 3 == 0} for n in range(228)]}
    said = "seeing: they type {n}\nthe people: one, busy\nactions: none"
    thoughts = [(1_000 + one["at"], [{"role": "user", "content": "x"}], said.replace("{n}", str(n))) for n, one in enumerate(film["thoughts"])]
    its = rows(thoughts, [(1_000.2 + 10 * n, f"line {n}") for n in range(228)], 1_000, film)
    left = [one for one in its if one[3] == OUT]
    assert len(its) == 80 and 50 <= len(left) <= 60 and its[10][:2] == (280, "they type 10 · one, busy")
    stays = [one[0] for one in its if one[3] == STAYS]
    one = left[20]
    since, until = max(at for at in stays if at < one[0]), min(at for at in stays if at > one[0])
    assert one[2] == [f"{10 * n} s: line {n}" for n in range(228) if since <= 10 * n + 0.2 <= until] and len(one[2]) > 3, (one, since, until)
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        answer = "changed: yes\nthing: no\nwho: No.\ndoing: they hold a pen\nseen: A desk."
        (folder / "day.1.jsonl").write_text("\n".join(json.dumps({"by": "stream", "what": "answered", "id": name, "at_ms": 5_000 + n, "words": {"text": text}}) for n, (name, text) in enumerate((("s-1-look", answer), ("s-2", "seeing: x"), ("s-3-look", "changed: no"), ("s-4-face", "them: smiles")))) + "\n")
        assert looks(folder, 0, 10**9) == [(5.0, "doing: they hold a pen | seen: A desk."), (5.002, "nothing is different")], looks(folder, 0, 10**9)
        sheet(its, folder)
        key, blank = (list(csv.reader(open(folder / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
    assert len(blank) == len(left) + min(STAY, len(stays)) + 1 and not any(cell in (OUT, STAYS) for row in blank for cell in row)

    def fill(passed=0, stands=0, wrong=0, rows_=999):
        out, n = [blank[0]], 0
        for row, (_, by) in zip(blank[1:rows_], key[1:]):
            n += by == OUT
            says = ("a hand", "so", "passed") if n <= passed else ("a hand", "so", "stands") if n <= passed + stands else ("a hand", "not so", "") if n <= passed + stands + wrong else ("", "", "")
            out.append([*row[:4], *(says if by == OUT else ("", "", ""))])
        return out
    assert [read(key, [fill(n, 7, 9), fill(rows_=12)]) for n in (2, 5, 6)] == [2, 5, 6] and read(key, [[blank[0], [*blank[1][:4], "a hand", "", ""]]]) is None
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
