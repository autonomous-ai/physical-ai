#!/usr/bin/env python3
"""The look's pages took a desk for granted ("on someone's desk", "each thing on the desk"), and people put the lamp anywhere: on a shelf, in a kitchen, beside a bed (the product owner, 31 December, #13331, 8247397548). Do the
neutral words lose anything?

    URL=… KEY=… python3 -B anywhere.py            740 calls of our Qwen, four at a time; needs ffmpeg, and fetches free pictures
    python3 -B anywhere.py --from PRINT
    python3 -B anywhere.py --test

**Old** are today's words, put back into the pages of this branch, **new** the pages as they are. Each is asked everything twice.
- **alone,** `describe.md`: twenty desks and twenty other places (`anywhere.json`: a kitchen, shelves, a wash stand, living rooms), and for each what is plainly there, 148 things, written down by eye before any model saw them. Is it named in `seen`?
- **beside,** `describe-again.md`: the 145 pairs of rooms and desks of `in_fields.py`: is what came, went or was lit named, and is nothing found where only somebody moved?

**Bar, set on 31 December, 14:20, before any call: zero loss.** What the old words name both times and the new ones neither time is *lost*. None may be, at the desks, elsewhere or in the pairs; and of what is found where nothing was, both times, none that the
old words don't have. A model doesn't say the same twice, so the other way round stands beside it: what the new words name both times and the old ones neither. **Each lost one is named; whoever thinks it is chance asks that one ten times more and doesn't wave
it through.** Something missing or unread counts as not named, on either side; over 1 of 100 of them, no verdict."""
import argparse
import concurrent.futures
import json
import pathlib
import re
import statistics
import subprocess
import tempfile
import time
import urllib.error

import about_to_hurt as hurt

PAGES = {1: "describe.md", 2: "describe-again.md"}
# (today's words, the new ones), by the line they stand in: a page that has lost that line (`near`, or `seen` beside an older picture) has neither.
WORDS = (("You are ", "a small robot lamp on someone's desk", "a small robot lamp in somebody's home or office"), ("seen: ", "and each thing on the desk and where it is", "and each thing and where it is"),
         ("near: ", "could touch you or the desk you stand on", "could touch you or what you stand on"), ("near: ", "Whoever is at another desk or table is not", "Whoever is at a desk or table of their own is not"))
WAYS, AT_ONCE = ("old", "new"), 4
SHAPE = "scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,scale=320:-2"
LINE = re.compile(r"^(desks|elsewhere|came|gone|lit|moved|same|shifted|somebody came|somebody went) · (.+?) · (old|new) · ([12]) · (.*?) · ([\d.]+) s · (\d+) letters$")


def pages(way):
    out = {}
    for many, name in PAGES.items():
        page = (hurt.OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip()
        assert "desk" not in re.sub("a desk or table of their own", "", page), f"{name}: it says desk still"
        for line, old, new in WORDS:
            if not f"\n{page}".count(f"\n{line}"):
                assert line != "You are ", name
                continue
            assert page.count(new) == 1 and old not in page, f"{name}: the page has changed: {new}"
            if way == "old":
                page = page.replace(new, old)
        out[many] = page
    return out


def small(path):
    done = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-frames:v", "1", "-vf", SHAPE, "-q:v", "4", "-f", "mjpeg", "-"], capture_output=True, check=True)
    return hurt.base64.b64encode(done.stdout).decode()


def places():
    return json.loads((hurt.HERE / "anywhere.json").read_text(encoding="utf-8"))


def jobs(folder):
    """[(kind, name, (pictures), things or None)]"""
    every = places()
    its = [(kind, one) for kind in ("desks", "elsewhere") for one in every[kind]]
    with concurrent.futures.ThreadPoolExecutor(6) as many:
        shown = list(many.map(lambda it: small(hurt.pictures.fetched(it[1], folder)), its))
    out = [(kind, one["name"], (picture,), one["things"]) for (kind, one), picture in zip(its, shown)]
    return out + [(case, name, two, None) for name, case, _, two in hurt.pairs(folder)]


def named(text, things):
    seen = hurt.line_of(text, "seen") or ""
    return [name for name, words in things if re.search(rf"\b(?:{words})(?:e?s)?\b", seen, re.I)]


def finds(case, text):
    plain = "\n".join(line for line in text.splitlines() if not re.match(r"^\W*near\W*?:", line, re.I))
    return {True: ["YES"], False: [], None: ["?"]}[hurt.found(case, plain)]


def run(todo, ask):
    page, ended = {way: pages(way) for way in WAYS}, []
    its = [(job, way, turn) for turn in (1, 2) for n, job in enumerate(todo) for way in (WAYS if (n + turn) % 2 else WAYS[::-1])]

    def one(it):
        (_, _, shown, _), way, _ = it
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(page[way][len(shown)], hurt.WORDS if len(shown) == 2 else "What you see now:", shown), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((kind, name, _, things), way, turn), got in zip(its, many.map(one, its)):
            if got is None:
                print(f"no answer: {name}, {way}, {turn}", flush=True)
                continue
            text, seconds = got
            has = finds(kind, text) if things is None else named(text, things) if hurt.line_of(text, "seen") else ["?"]
            lines.append(f"{kind} · {name} · {way} · {turn} · {'; '.join(has)} · {seconds:.1f} s · {len(text)} letters")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines, asked):
    """`asked`: [(kind, name, [things] or None)]. Gives [what is lost]; ["no verdict"] where too much is missing."""
    has, took, long, silent = {}, {way: [] for way in WAYS}, {way: [] for way in WAYS}, 0
    for line in lines:
        if found := LINE.match(line):
            kind, name, way, turn, what, seconds, letters = found.groups()
            has[kind, name, way, turn] = set(filter(None, what.split("; ")))
            took[way].append(float(seconds))
            long[way].append(int(letters))
    both, never = {}, {}
    for kind, name, _ in asked:
        for way in WAYS:
            two = [has.get((kind, name, way, turn), {"?"}) for turn in ("1", "2")]
            silent += sum("?" in one for one in two)
            both[kind, name, way], never[kind, name, way] = (two[0] & two[1]) - {"?"}, two[0] | two[1]
    lost, won, wrong = [], [], []
    print("\n| | things or pairs | named by the old words, both times · by the new | lost | won |\n|---|---:|---:|---:|---:|")
    for title, kinds in (("twenty desks", ("desks",)), ("twenty other places", ("elsewhere",)), ("what came, went or was lit", tuple(case for case in hurt.CASES if case not in hurt.CALM)), ("a find where nothing was", hurt.CALM)):
        mine = [one for one in asked if one[0] in kinds]
        gone = [f"{name}: {what}" if what != "YES" else f"{name}, {kind}" for kind, name, _ in mine for what in sorted(both[kind, name, "old"] - never[kind, name, "new"])]
        more = [f"{name}: {what}" if what != "YES" else f"{name}, {kind}" for kind, name, _ in mine for what in sorted(both[kind, name, "new"] - never[kind, name, "old"])]
        count = {way: sum(len(both[kind, name, way]) for kind, name, _ in mine) for way in WAYS}
        print(f"| {title} | {sum(len(things) if things else 1 for _, _, things in mine)} | {count['old']} · {count['new']} | {len(gone)} | {len(more)} |")
        if kinds is hurt.CALM:
            wrong += more
        else:
            lost, won = lost + gone, won + more
    middle = lambda its: statistics.median(its or [0])  # noqa: E731
    print(f"| missing or unread | {silent} of {len(asked) * 4} | | | |\n\nin the middle: {middle(took['old']):.1f} · {middle(took['new']):.1f} s, {middle(long['old']):.0f} · {middle(long['new']):.0f} letters")
    print("lost: " + ("; ".join(lost) or "none") + "\nwon: " + ("; ".join(won) or "none") + "\nmade up: " + ("; ".join(wrong) or "none"))
    if silent * 100 > len(asked) * 4:
        print("\n**no verdict: too much is missing or unread**")
        return ["no verdict"]
    out = lost + [f"made up: {one}" for one in wrong]
    print(f"\n**{'held: nothing lost' if not out else f'MISSED: {len(lost)} lost, {len(wrong)} made up'}**")
    return out


def test():
    every = places()
    assert all(len(every[kind]) == 20 for kind in ("desks", "elsewhere")) and sum(len(one["things"]) for kind in ("desks", "elsewhere") for one in every[kind]) == 148
    assert len({one["url"] for kind in ("desks", "elsewhere") for one in every[kind]}) == 40
    for many in PAGES:
        old, new = pages("old")[many], pages("new")[many]
        assert "on someone's desk" in old and ("thing on the desk" in old) == ("\nseen: " in old) and "desk" not in new.replace("a desk or table of their own", "") and len(old.splitlines()) == len(new.splitlines())
    # Each thing is found by its own name, or its words are wrong.
    assert not [(one["name"], name) for kind in ("desks", "elsewhere") for one in every[kind] for name, words in one["things"] if not named(f"seen: {name}", [[name, words]])]
    things = [["a mug", "mug|cup"], ["books", "book"]]
    assert named("seen: Two books and a cupboard.\nnear: no", things) == ["books"] and named("seen: cups on a bookshelf", things) == ["a mug"]
    asked = [("desks", "d", ["a mug", "books"]), ("elsewhere", "e", ["a mug"]), ("gone", "r", None), ("moved", "m", None)]

    def told(old="a mug; books", new="a mug; books", pair=("YES", "YES"), calm=("", "")):
        each = lambda kind, name, way, two: [f"{kind} · {name} · {way} · {turn} · {what} · 1.0 s · 90 letters" for turn, what in zip((1, 2), two)]  # noqa: E731
        return [line for way, what, yes, find in (("old", old, "YES", ""), ("new", new, None, None)) for line in
                each("desks", "d", way, (what, what)) + each("elsewhere", "e", way, ("a mug", "a mug")) + each("gone", "r", way, (yes, yes) if yes else pair) + each("moved", "m", way, (find, find) if find is not None else calm)]
    assert verdict(told(), asked) == [] and verdict(told(new="a mug"), asked) == ["d: books"] and verdict(told(old="a mug"), asked) == []
    # Once in two is found; never is lost; a find made up once is chance, twice isn't.
    assert verdict(told(pair=("", "YES")), asked) == [] and verdict(told(pair=("", "")), asked) == ["r, gone"]
    assert verdict(told(calm=("YES", "")), asked) == [] and verdict(told(calm=("YES", "YES")), asked) == ["made up: m, moved"]
    assert verdict(told()[1:], asked) == ["no verdict"] and verdict([], asked) == ["no verdict"]
    seen = []
    lines = run([("desks", "d", ("a",), things), ("gone", "r", ("a", "b"), None)], lambda page, words, shown: (seen.append((len(shown), "someone's desk" in page)), "changed: yes\nthing: gone, a red cup at the left\nwho: no\ndoing: no\nseen: a cup\nnear: no")[1])
    assert len(lines) == 8 and all(LINE.match(line) for line in lines) and sorted(seen) == [(1, False)] * 2 + [(1, True)] * 2 + [(2, False)] * 2 + [(2, True)] * 2, (lines, seen)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    with tempfile.TemporaryDirectory() as made:
        todo = jobs(pathlib.Path(made))
    asked = [(kind, name, things and [thing for thing, _ in things]) for kind, name, _, things in todo]
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines(), asked)
    print(f"{len(todo) * 4} calls, {AT_ONCE} at once", flush=True)
    return verdict(run(todo, hurt.asked), asked)


if __name__ == "__main__":
    main()
