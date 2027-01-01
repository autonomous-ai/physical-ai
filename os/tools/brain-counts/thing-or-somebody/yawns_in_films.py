#!/usr/bin/env python3
"""A yawn by the face's own points alone, no model asked: is it told from talk, laughter and a mouth that stands open? (F of 8272867081 on #13392)

    python3 -B yawns_in_films.py --test
    python3 -B yawns_in_films.py LOOKS --words ami_public_manual_1.6.2.zip [--half first|second] [--list]     LOOKS: a folder with FILM.txt, by `pai-eyes`' example `mouths`

The looks are the lamp's own: its finder, its mesh, four a second (`cargo run --release -p pai-eyes --example mouths`; how to cut the films stands there). The films are the close cameras of the fourth
meetings of the AMI corpus (CC BY 4.0), TS3003d to TS3012d and one of ES2014d. Ten yawns in them were heard and marked by the corpus's own writers; what was seen besides is in `yawns_in_films.json`, by eye.

**The rule,** found on the first half (groups 3 to 7) and fixed before the second was looked at:
- the lips stand 0.10 of the face's height apart or more in five looks in a row, one dip to 0.08 allowed, and 0.14 at the widest. Talk and laughter reach that for a look or two
- the mouth is no wider than 1.15 of what is usual for that face in the last minute: a laugh's is. And the face is turned no further than 0.8 (the nose's tip off the middle between the eyes, over their
  distance): from the side the mesh guesses
- it comes from a shut mouth and goes back to one: under 0.06 in half of the looks of the three seconds before the whole hill, and of those behind it, and the hill lasts ten seconds at the most
- no voice of theirs meanwhile. Here by the corpus's own words, the best a lamp could know; the count without it stands beside

**Bars (the PM's):** 9 of 10 yawns; in an hour of people talking at most one that wasn't. A yawn behind a hand or seen from the side can't be had by points: those are counted apart, and named.
**Read, 1 January 2027: MISSED.** Of the yawns with the mouth to be seen 6 of 12 on the first half with 1 wrong in 7.5 hours, and on the second, which the rule hadn't seen, **1 of 7** with 4 in 10.5. (First told as 6 of 8 and 1 of 6: I had passed over five.)
The hills are as the rule has them, but people sit further turned, yawn for a second only, speak right behind it or stifle it. Fitted to all 18 hours the most is 13 of 19 at 0.8 wrong an hour, and they yawned once an hour. So no judge; as a reason to look see `yawns_asked.py`.
*It can't show* the lamp's own lens and light, a face as near as at a desk, other people than students of 2005, most of them men; nor a yawn that nobody heard and that this net (`--list`) passes over as well."""
import argparse, json, pathlib, re, statistics, sys, zipfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
# Of group 7 two cameras had not been read yet as the rule was fixed, so they stand with the second half.
HALVES = {"first": ("TS3003", "TS3004", "TS3005", "TS3006", "TS3007d.Closeup1", "TS3007d.Closeup2"), "second": ("TS3007d.Closeup3", "TS3007d.Closeup4", "TS3008", "TS3009", "TS3010", "TS3011", "TS3012", "ES2014")}
OPEN, DIP, WIDEST, LOOKS, WIDE, TURN, SHUT, MOST_S = 0.10, 0.08, 0.14, 5, 1.15, 0.8, 0.06, 10
AT, GAP, WIDTH, TURNED = 0, 1, 2, 3


def looks(text):
    """[(second, the lips' gap, the mouth's width, how far the face is turned)], None for all three where there is no face"""
    rows = (line.split() for line in text.splitlines())
    return [(float(row[0]), None, None, None) if len(row) == 2 else (float(row[0]), float(row[4]), float(row[5]), abs(float(row[7]))) for row in rows if len(row) in (2, 9)]


def tops(seen, least=LOOKS, widest=WIDEST, wide=WIDE, turn=TURN):
    """[(its first look, its last)] of each time the lips stand open so long and so far"""
    gap, out, n = [look[GAP] or 0 for look in seen], [], 0
    while n < len(gap):
        last, dips = n, 0
        while gap[n] >= OPEN and last + 1 < len(gap):
            if gap[last + 1] >= OPEN:
                last += 1
            elif gap[last + 1] >= DIP and not dips and last + 2 < len(gap) and gap[last + 2] >= OPEN:
                last, dips = last + 2, 1
            else:
                break
        part = [look for look in seen[n:last + 1] if look[GAP] is not None]
        if gap[n] >= OPEN and last - n + 1 >= least and max(gap[n:last + 1]) >= widest:
            usual = [look[WIDTH] for look in seen[max(0, n - 240):n] if look[GAP] is not None]
            if statistics.median(look[WIDTH] for look in part) <= wide * (statistics.median(usual) if usual else 1) and statistics.median(look[TURNED] for look in part) <= turn:
                out.append((n, last))
        n = last + 1
    return out


def yawns(seen, spoken=None):
    """[(second it is at its top from, for how long)]; `spoken(since, until)`: how many seconds of words of theirs"""
    gap, out = [look[GAP] or 0 for look in seen], []
    for first, last in tops(seen):
        a, b = first, last
        while a > 0 and gap[a - 1] >= SHUT:
            a -= 1
        while b + 1 < len(gap) and gap[b + 1] >= SHUT:
            b += 1
        shut = lambda part: len(has := [look[GAP] for look in part if look[GAP] is not None]) >= 4 and 2 * sum(one < SHUT for one in has) >= len(has)
        since, lasts = seen[first][AT], (last - first + 1) / 4
        if b - a + 1 <= 4 * MOST_S and shut(seen[max(0, a - 12):a]) and shut(seen[b + 1:b + 13]) and (spoken is None or spoken(since - 0.25, since + lasts + 0.25) <= 0.1):
            out.append((since, lasts))
    return out


def words(corpus, film):
    """[(from, to)] of each word and laugh of who sits before that camera"""
    meeting, camera = film.split(".")
    every = corpus.read("corpusResources/meetings.xml").decode("latin-1")
    at = every.index(f'observation="{meeting}"')
    who = {camera: agent for agent, camera in re.findall(r'nxt_agent="(\w)"[^>]*?camera="([^"]*)"', every[every.rfind("<meeting ", 0, at):every.index("</meeting>", at)])}[camera]
    out = []
    for kind, tag in re.findall(r"<(w|vocalsound) ([^>]*)", corpus.read(f"words/{meeting}.{who}.words.xml").decode("latin-1")):
        times = [re.search(name + r'="([\d.]+)"', tag) for name in ("starttime", "endtime")]
        if all(times) and 'punc="true"' not in tag and (kind == "w" or "laugh" in tag):
            out.append(tuple(float(one[1]) for one in times))
    return out


def is_at(found, at):
    """Whether what was found (its top from, for) is the yawn marked at that second"""
    return found[0] - 3 <= at <= found[0] + found[1] + 2


def count(films, marks, said):
    """{with or without the voice: (marked and seen found, [those missed], [(film, second) found and not marked])}"""
    out = {}
    for name, hears in (("no voice of theirs", True), ("whatever is heard", False)):
        found = {film: yawns(seen, (lambda a, b, of=film: sum(max(0, min(b, y) - max(a, x)) for x, y in said[of])) if hears else None) for film, seen in films.items()}
        here = [one for one in marks if one["film"] in films and one["shows"] == "yawn"]
        hit = [one for one in here if any(is_at(f, one["at"]) for f in found[one["film"]])]
        wrong = [(film, f[0]) for film, every in found.items() for f in every if not any(one["film"] == film and is_at(f, one["at"]) for one in marks)]
        out[name] = (len(hit), [(one["film"], one["at"]) for one in here if one not in hit], wrong)
    return out


def test():
    hill = lambda *gaps, width=0.75, turned=0.5: [(0, gap, width, turned) for gap in gaps]
    def film(*parts):
        return [(n / 4, *look[1:]) for n, look in enumerate(look for part in parts for look in part)]
    shut = hill(*[0.01] * 40)
    yawn = hill(0.02, 0.05, 0.09, 0.12, 0.15, 0.17, 0.16, 0.13, 0.07)
    assert yawns(film(shut, yawn, shut)) == [(10.75, 1.25)]
    assert not yawns(film(shut, hill(0.05, 0.12, 0.17, 0.05, 0.13, 0.04), shut)), "talk"
    assert not yawns(film(shut, [(0, gap, 1.0, 0.5) for _, gap, *_ in yawn], shut)), "a laugh is wide"
    assert not yawns(film(shut, [(0, gap, 0.75, 1.2) for _, gap, *_ in yawn], shut)), "from the side"
    assert not yawns(film(hill(*[0.07] * 40), yawn, hill(*[0.07] * 40))), "a mouth that stands open"
    assert not yawns(film(shut, yawn)) and not yawns(film(shut, hill(*[0.15] * 60), shut))
    assert len(yawns(film(shut, hill(0.11, 0.12, 0.085, 0.15, 0.12), shut))) == 1 and not yawns(film(shut, hill(0.11, 0.12, 0.085, 0.12, 0.085, 0.15, 0.12), shut))
    assert not yawns(film(shut, yawn, shut), lambda a, b: 0.5) and len(yawns(film(shut, yawn, shut), lambda a, b: 0.0)) == 1
    assert looks("0.25 -\n0.5 0.3 0.5 0.5 0.0123 0.75 0.2 -0.6 0.3\nhalf a li") == [(0.25, None, None, None), (0.5, 0.0123, 0.75, 0.6)]
    both = {"a.C": film(shut, yawn, shut), "b.C": film(shut, yawn, shut)}
    marks = [{"film": "a.C", "at": 11, "shows": "yawn"}, {"film": "a.C", "at": 2, "shows": "yawn"}, {"film": "a.C", "at": 3, "shows": "hand"}]
    assert count(both, marks, {"a.C": [], "b.C": [(10, 12)]}) == {"no voice of theirs": (1, [("a.C", 2)], []), "whatever is heard": (1, [("a.C", 2)], [("b.C", 10.75)])}
    assert all(one["shows"] in ("yawn", "hand", "side", "doubt") for one in json.loads((HERE / "yawns_in_films.json").read_text(encoding="utf-8"))["marks"])
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?", type=pathlib.Path)
    given.add_argument("--words", type=pathlib.Path)
    given.add_argument("--half", choices=HALVES)
    given.add_argument("--list", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    wanted = HALVES[given.half] if given.half else sum(HALVES.values(), ())
    films = {path.stem: looks(path.read_text()) for path in sorted(given.folder.glob("*.txt")) if path.stem.startswith(wanted)}
    if given.list:
        # The net for the eye: wider than the rule in every way, and without the voice, so that it finds what the rule passes over.
        return print("\n".join(f"{film} {seen[a][AT]}" for film, seen in films.items() for a, _ in tops(seen, least=4, widest=0.10, wide=1.3, turn=1.0)))
    hours = sum(look[GAP] is not None for seen in films.values() for look in seen) / 14400
    marks = json.loads((HERE / "yawns_in_films.json").read_text(encoding="utf-8"))["marks"]
    corpus = zipfile.ZipFile(given.words)
    here = [one for one in marks if one["film"] in films]
    print(f"{len(films)} films, {hours:.1f} hours with a face; yawns by ear or eye: {len(here)}, of these behind a hand {sum(one['shows'] == 'hand' for one in here)}, from the side {sum(one['shows'] == 'side' for one in here)}, in doubt {sum(one['shows'] == 'doubt' for one in here)}")
    for name, (hit, missed, wrong) in count(films, marks, {film: words(corpus, film) for film in films}).items():
        print(f"\n| {name} | |\n|---|---:|\n| yawns to be seen, found | {hit} of {hit + len(missed)} |\n| found and none | {len(wrong)}, {len(wrong) / hours:.2f} an hour |")
        print("".join(f"- missed: {film} {at}\n" for film, at in missed) + "".join(f"- none: {film} {at}\n" for film, at in wrong), end="")


if __name__ == "__main__":
    sys.exit(main())
