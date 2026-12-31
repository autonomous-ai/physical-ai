#!/usr/bin/env python3
"""Three wordings of the look's `near`, side by side. By print 4650 the first knows an arm 12 times of 12 and takes nobody for somebody, but beside an older picture it says "yes" of 4 of 10 who are further back: they sit at *a* desk, and it asks for "the desk you stand on" (the PM, 8244596195 on #13331, 31 December).

    URL=… KEY=… python3 -B near_words.py FOLDER [FOLDER …]     FOLDER: films/arms and films/moves, as for `near_or_not.py`
    python3 -B near_words.py --from PRINT
    python3 -B near_words.py --test

- **`desk`:** Brain Loop's, as it was asked
- **`reach`:** the PM's thought: could they touch it from where they are?
- **`own`:** the first with what it isn't: another desk or table further off
The 50 pictures of `near.json` and **ten more with people further back that no wording had been seen on**; each alone and beside an older picture.

**Bars, those of `near_or_not.py`, for each way of asking,** 31 December, 12:00, before any call: "yes" at 18 of 20 at the desk · at 1 at most of 20 with nobody · at 2 at most of the ten further back that print 4650 had, *and at 2 at most of the ten new ones*. What's missing or unread counts against it. More than one holds: the one with fewer wrong in all."""
import argparse
import collections
import concurrent.futures
import json
import pathlib
import re
import sys
import tempfile

import about_to_hurt as hurt
import near_or_not as near

LINES = {
    "desk": (near.LINE_1, near.LINE_2),
    "reach": ("near: yes or no: whether somebody is so close right now that they could touch you from where they are. An arm, a sleeve or a hand that close is enough, and whoever sits or stands at another desk or table is not",
              "near: yes or no: whether somebody in the newer picture is so close that they could touch you from where they are. An arm, a sleeve or a hand that close is enough, and whoever sits or stands at another desk or table is not"),
    "own": ("near: yes or no: whether somebody is at your own desk right now, the one you stand on. An arm, a sleeve or a hand there is enough, and whoever is at another desk or table, or further back in the room, is not",
            "near: yes or no: whether somebody is at your own desk in the newer picture, the one you stand on. An arm, a sleeve or a hand there is enough, and whoever is at another desk or table, or further back in the room, is not"),
}
KINDS = {"arms": 12, "seen": 8, "nobody": 20, "far": 10, "new": 10}
LINE = re.compile(r"^(arms|seen|nobody|far|new) · (\S+) · (alone|beside) · (desk|reach|own) · (yes|no|\?) · ([\d.]+) s · ")


def pages(way):
    out = near.pages("near")
    for many, old in ((1, near.LINE_1), (2, near.LINE_2)):
        assert out[many].count(old) == 1
        out[many] = out[many].replace(old, LINES[way][many - 1])
    return out


def jobs(folders, folder):
    """[(kind, name, form, (pictures))]"""
    where = {path.stem: path for one in folders for path in pathlib.Path(one).glob("*.mp4")}
    out = [(kind, name, form, shown) for _, kind, name, form, shown in near.near_jobs(where, folder)]
    more = json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))["ten more further back"]
    for n, one in enumerate(more, 1):
        file = hurt.pictures.fetched(one, folder)
        darker, now = near.jpeg(file, darker=True), near.jpeg(file)
        out += [("new", f"n{n:02}", "alone", (now,)), ("new", f"n{n:02}", "beside", (darker, now))]
    return out


def run(todo, ask):
    page, names, lines = {way: pages(way) for way in LINES}, list(LINES), []
    its = [(job, way) for n, job in enumerate(todo) for way in names[n % 3:] + names[:n % 3]]

    def one(it):
        (_, _, _, shown), way = it
        for _ in range(2):
            began = near.time.monotonic()
            try:
                return ask(page[way][len(shown)], hurt.WORDS if len(shown) == 2 else "What you see now:", shown), near.time.monotonic() - began
            except OSError as error:
                if getattr(error, "code", 500) in (400, 401, 403):
                    return None
                near.time.sleep(3)
        return None
    with concurrent.futures.ThreadPoolExecutor(near.second.AT_ONCE) as many:
        for ((kind, name, form, _), way), got in zip(its, many.map(one, its)):
            if got is None:
                print(f"no answer: {name}, {form}, {way}", flush=True)
                continue
            text, seconds = got
            says = near.is_near(text)
            wrong = says != ("yes" if kind in ("arms", "seen") else "no")
            lines.append(f"{kind} · {name} · {form} · {way} · {says} · {seconds:.1f} s · {(hurt.line_of(text, 'seen') or '')[:300] if wrong else ''}")
            print(lines[-1], flush=True)
    return lines


def verdict(lines):
    """{way: [what it misses]}"""
    got = collections.Counter((found[1], found[3], found[4], found[5]) for line in lines if (found := LINE.match(line)))
    out, wrong = {}, {}
    print("\n| `near: yes`, alone · beside an older one | " + " | ".join(LINES) + " | wanted |\n|---|" + "---:|" * 3 + "---|")
    yes = lambda way, form, *kinds: sum(got[kind, form, way, "yes"] for kind in kinds)  # noqa: E731
    # Of those that ought to be "no", all that aren't.
    not_no = lambda way, form, kind: KINDS[kind] - got[kind, form, way, "no"]  # noqa: E731
    for name, cell, wanted in (("at the desk, of 20", lambda w, f: yes(w, f, "arms", "seen"), "18"), ("*of these an arm, a hand, a torso, of 12*", lambda w, f: yes(w, f, "arms"), ""), ("nobody, of 20", lambda w, f: not_no(w, f, "nobody"), "at most 1"),
                               ("further back, the ten of 4650", lambda w, f: not_no(w, f, "far"), "at most 2"), ("further back, ten new ones", lambda w, f: not_no(w, f, "new"), "at most 2")):
        print(f"| {name} | " + " | ".join(f"{cell(way, 'alone')} · {cell(way, 'beside')}" for way in LINES) + f" | {wanted} |")
    for way in LINES:
        out[way], wrong[way] = [], 0
        for form in near.FORMS:
            here, empty, far, new = yes(way, form, "arms", "seen"), not_no(way, form, "nobody"), not_no(way, form, "far"), not_no(way, form, "new")
            wrong[way] += 20 - here + empty + far + new
            out[way] += [f"{form}: {here} of 20 at the desk"] * (here < 18) + [f"{form}: {empty} of 20 with nobody"] * (empty > 1) + [f"{form}: {far} of the ten further back"] * (far > 2) + [f"{form}: {new} of the ten new ones"] * (new > 2)
    print()
    for way in LINES:
        print(f"**`{way}`: {'held' if not out[way] else 'MISSED: ' + '; '.join(out[way])}**, {wrong[way]} of 120 wrong, missing or unread")
    return out


def test():
    for way in LINES:
        for many, count in ((1, "four"), (2, "eight")):
            page = pages(way)[many]
            assert f"Answer in {count} lines" in page and len(re.findall("^near: ", page, re.M)) == 1, way
    assert pages("desk") == near.pages("near") and "touch you" in pages("reach")[2] and "newer picture" in pages("own")[2] and "newer picture" not in pages("own")[1].split("near: ")[1].splitlines()[0]
    assert len(json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))["ten more further back"]) == 10

    def made(**yes):
        yes = {"arms": 12, "seen": 8, "nobody": 0, "far": 0, "new": 0, **yes}
        return [f"{kind} · {kind}{n} · {form} · {way} · {'yes' if n < yes[kind] else 'no'} · 1.0 s · x" for way in LINES for form in near.FORMS for kind, of in KINDS.items() for n in range(of)]
    assert verdict(made(arms=10, nobody=1, far=2, new=2)) == {way: [] for way in LINES}
    assert all(len(misses) == 8 for misses in verdict(made(arms=9, nobody=2, far=3, new=3)).values())
    # One that isn't there is wrong on whichever side it stands.
    gone = verdict([line for line in made() if not (" · reach · " in line and line.startswith(("new", "seen")))])
    assert gone["reach"] == ["alone: 12 of 20 at the desk", "alone: 10 of the ten new ones", "beside: 12 of 20 at the desk", "beside: 10 of the ten new ones"] and gone["own"] == [], gone
    seen = []
    lines = run([("new", "n01", "alone", ("a",)), ("arms", "p01", "beside", ("a", "b"))], lambda page, words, shown: (seen.append((len(shown), "touch you" in page, "your own desk" in page, "older" in words)), "seen: x\nnear: yes")[1])
    assert len(lines) == 6 and all(LINE.match(line) for line in lines) and sorted(seen) == [(1, False, False, False), (1, False, True, False), (1, True, False, False), (2, False, False, True), (2, False, True, True), (2, True, False, True)], (seen, lines)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folders", nargs="*")
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not given.folders:
        sys.exit(__doc__)
    with tempfile.TemporaryDirectory() as made:
        todo = jobs(given.folders, pathlib.Path(made))
    print(f"{len(todo) * 3} calls, {near.second.AT_ONCE} at once", flush=True)
    verdict(run(todo, hurt.asked))


if __name__ == "__main__":
    main()
