#!/usr/bin/env python3
"""Where no eyes are read, may a look alone go by a head turned nearly straight to the lamp, and not by 60 degrees? What would that lose? (`eighth/narrow-glance`, #13196.) Out of the bus's record, no model; no name and no id printed.
topics: humans/faces/tracked

    narrow_or_wide.py --day 2026-12-30 --from 14:40 --to 15:35 BUS…        --from and --to as often as wanted, in pairs
    narrow_or_wide.py --test

The eyes answer for it: only looks in which their gaze was read (`looking`) and the head could be measured as well (`yaw`) are counted, and each mark of the head is held against what the eyes said in that same look.
- *wide*: `facing`, 60 degrees and more towards an edge. *narrow*: `facing::straight`, 16, with as much more towards an edge
- *kept*: of the looks that the eyes call a look at the lamp, how many the mark does too. *let through*: of those they call none, how many it takes for one
- *a stretch*: looks one after another of the same face in which the eyes say yes, two and more, none over a second apart. It is *kept* if the mark says yes in two in a row, as `pai-attention` wants two
**Bars, set before any run,** over 100 looks at the lamp and 20 stretches: the narrow one keeps two thirds of the stretches and more: join it. A third and fewer: it takes the look back from most who really look, so not so. Between: said, and it's a choice. Beside it must stand what it wins: it lets through at most half of what the wide one does, else it isn't worth its loss.
**What it can't say:** the eyes are read for the largest face alone, and mostly for one at the desk; whoever is never read may hold their head otherwise. And their word is a vote over the last second, so just as somebody turns, the two may differ for a look or two."""
import argparse
import collections
import datetime
import sys

import glances as gl
import one_thing as ot
import why_it_says_yes as wy

MARK, APART = 16.0, 1_000
MARKS = ("wide", "narrow")


def says(face):
    """(the eyes' word, {mark: its word}), or None where either can't be told."""
    seen = wy.look(face)
    if face.get("looking") is None or seen["turn"] is None:
        return None
    return bool(face["looking"]), {"wide": bool(face.get("facing")), "narrow": seen["turn"] <= MARK * seen["allowed"] / wy.WIDE}


def count(rows):
    """(Counter of (the eyes' word, mark, its word), [{mark: whether it said yes twice in a row}] of each stretch, looks the head couldn't be measured in though the eyes said yes)"""
    looks, stretches, running, dark = collections.Counter(), [], {}, 0

    def close(name):
        its = running.pop(name, None)
        if its and len(its["words"]) > 1:
            stretches.append({mark: any(a[mark] and b[mark] for a, b in zip(its["words"], its["words"][1:])) for mark in MARKS})
    for at, topic, body in rows:
        if topic != gl.FACES:
            continue
        for face in body.get("faces") or []:
            name, word = face["id"], says(face)
            dark += bool(face.get("looking")) and word is None
            if name in running and at - running[name]["at"] > APART:
                close(name)
            if word is None or not word[0]:
                # A look the head can't be measured in ends nothing, and says no by either mark.
                if word is None and face.get("looking") and name in running:
                    running[name]["words"].append(dict.fromkeys(MARKS, False))
                    running[name]["at"] = at
                else:
                    close(name)
            else:
                one = running.setdefault(name, {"at": at, "words": []})
                one["words"].append(word[1])
                one["at"] = at
            if word:
                for mark in MARKS:
                    looks[word[0], mark, word[1][mark]] += 1
    for name in list(running):
        close(name)
    return looks, stretches, dark


def tell(looks, stretches, dark):
    of = {word: looks[word, "wide", True] + looks[word, "wide", False] for word in (True, False)}
    share = lambda n, all_: f"{100 * n / all_:.0f} of 100" if all_ else "–"  # noqa: E731
    print(f"{of[True]} looks that the eyes call a look at the lamp, {of[False]} that they call none; in {dark} more of the first the head couldn't be measured\n")
    print("| the head's mark | keeps, of the eyes' looks | keeps, of their stretches | lets through, of those that are none |\n|---|---:|---:|---:|")
    for mark in MARKS:
        kept = sum(one[mark] for one in stretches)
        print(f"| {mark} | {looks[True, mark, True]} · {share(looks[True, mark, True], of[True])} | {kept} of {len(stretches)} · {share(kept, len(stretches))} | {looks[False, mark, True]} · {share(looks[False, mark, True], of[False])} |")
    if of[True] < 100 or len(stretches) < 20:
        verdict = "too few to say"
    else:
        kept = sum(one["narrow"] for one in stretches)
        verdict = "it keeps enough" if 3 * kept >= 2 * len(stretches) else "it loses most who really look" if 3 * kept <= len(stretches) else "between: a choice"
        verdict += "; and it lets through at most half as many" if 2 * looks[False, "narrow", True] <= looks[False, "wide", True] else "; but it isn't worth it, it lets through over half as many"
    print(f"\n**{verdict}**")
    return verdict


def test():
    def rows(*people):
        """[(looks, gap in ms, turn in degrees, the eyes' word)] one after another, of one face each"""
        out, at = [], 0
        for n, (looks, gap, turn, word) in enumerate(people):
            for _ in range(looks):
                at += gap
                face = {"id": f"f{n}", "xmin": 0.45, "xmax": 0.55, "yaw": None if turn is None else turn / 57.2958, "facing": None if turn is None else turn <= 60}
                out.append((at, gl.FACES, {"faces": [{**face, **({} if word is None else {"looking": word})}]}))
        return out
    straight, half, screen = (5, 250, 8, True), (5, 250, 35, True), (40, 250, 35, False)
    assert tell(*count(rows(*[straight, screen] * 30))) == "it keeps enough; and it lets through at most half as many"
    assert tell(*count(rows(*[half, screen] * 30))) == "it loses most who really look; and it lets through at most half as many"
    assert tell(*count(rows(*[straight, half, screen] * 15))).startswith("between")
    assert "isn't worth" in tell(*count(rows(*[straight, (40, 250, 8, False)] * 30)))
    assert tell(*count(rows(*[straight] * 3))) == "too few to say"
    # Eyes not read say nothing; a head not measured is told apart; one look alone is no stretch, nor are two over a second apart.
    looks, stretches, dark = count(rows((9, 250, 8, None), (3, 250, None, True), (1, 250, 8, True), (4, 1_500, 8, True)))
    assert (sum(looks.values()), len(stretches), dark) == (2 * 5, 0, 3), (looks, stretches, dark)
    # One nearly straight look among the others is not two in a row.
    one = rows((2, 250, 35, True))
    one += [(at + 500, topic, {"faces": [{**body["faces"][0], "yaw": 0.1}]}) for at, topic, body in one[:1]]
    assert count(sorted(one, key=lambda row: row[0]))[1] == [{"wide": True, "narrow": False}]
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin", action="append", default=[])
    given.add_argument("--to", action="append", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.begin or len(given.begin) != len(given.to):
        sys.exit("--from and --to go in pairs")
    zone = datetime.timezone(datetime.timedelta(hours=7))
    times = [tuple(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=zone).timestamp() * 1000 for clock in pair) for pair in zip(given.begin, given.to)]
    every = [one for name in given.files for one in ot.messages(name, (gl.FACES,)) if one[1] == gl.FACES and any(a <= one[0] <= b for a, b in times)]
    tell(*count(ot.need(sorted(every, key=lambda one: one[0]), gl.FACES)))


if __name__ == "__main__":
    main()
