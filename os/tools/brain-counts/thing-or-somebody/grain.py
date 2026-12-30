#!/usr/bin/env python3
"""**The grain in these pictures is a reckoned one, not the lamp's camera's** (Look-up's, `nobody_there.py`: the same spread at every point, 7 of 255). So this says whether grain CAN make the small look dream, and not how often it does on a lamp.

After a good cut about one look in three still finds something where nothing is, and the PM's own pictures at rest gave 1 in 20. Is that the grain of a room at night (Touch's guess), or the dark itself?

    URL=… KEY=… python3 -B grain.py             72 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B grain.py --also-same             18 more: the fifth kind
    python3 -B grain.py --read PRINT            the verdict anew from a print in which a reader has put a wrong `YES` or `no` right
    python3 -B grain.py --dry FOLDER            fetches and makes the pictures, asks nobody
    python3 -B grain.py --test

Eighteen empty rooms of `empty.json`, each asked of twice at once with the lamp's own question (`describe-again.md`). The two pictures lie exactly on each other and nothing is different in them but the grain: so every find is a dream.

| kind | mean light | the two pictures |
|---|---|---|
| day | as it is | the same picture twice |
| day, grainy | as it is | fresh grain in each |
| **dark** | 26 | the same picture twice, **dark and without grain: the one that tells** |
| dark, grainy | 26 | fresh grain in each |
| *dark, same grain (`--also-same`)* | 26 | *the same grain in both* |

**Bars, set before any run; a find is a thing, or somebody who came or left:**
- **the pictures show the fault:** `dark, grainy` finds something in 4 of 18 at least. Else nothing is proven, and the lamp's third has another cause than a grain like this
- **`day`:** 1 of 18 at most, else the question dreams of itself, and the other rows say nothing
- **it's the grain:** `dark` in 1 of 18 at most, and `dark, grainy` in at least 4 more than `dark`
- **it's the dark:** `dark` in at most 2 fewer than `dark, grainy`
- anything between: both have a part in it, and no verdict
- an answer that can't be read, or none, counts against what is to be shown: as a find in `day` and `dark` for "it's the grain", as none in `dark` for "it's the dark", as none in `dark, grainy` for the fault

**One thing it can't tell by four kinds:** without grain the two pictures are the same to the last point, and a model may simply see that. The fifth kind, the same grain in both, tells that apart: dreams it there too, it's the look of the grain; if not, it's that the two differ.
It can't show either: the lamp's own light, lens and room, an arm that stands a hair off, somebody in the room.
The pictures are free and nobody is in them: what it says may be printed."""
import argparse
import collections
import contextlib
import io
import json
import os
import pathlib
import random
import re
import statistics
import sys
import tempfile
import time
import urllib.error

import nobody_there
from nobody_there import HERE, WORDS, asked, jpeg, question, rows_of, what_it_says

KINDS, SAME = ("day", "day, grainy", "dark", "dark, grainy"), "dark, same grain"
# Two of the twenty are other files on Commons by now than the ones that were looked at.
OTHER_BY_NOW = (12, 16)
MANY, DARK, GRAIN = 18, nobody_there.DARK[0], nobody_there.GRAIN


def lit(rows, mean, grain, seed):
    """As dark as `mean`, or as it is with none, and as grainy as `grain`: `nobody_there.night`, each of the two by itself."""
    now = sum(sum(row[::31]) for row in rows) / sum(len(row[::31]) for row in rows)
    share, by = 1 if mean is None else mean / max(now, 1), random.Random(seed)
    grains = [by.gauss(0, grain) if grain else 0 for _ in range(8191)]
    out, at = [], 0
    for row in rows:
        out.append(bytes(min(255, max(0, round(light * share + grains[(at + k) % 8191]))) for k, light in enumerate(row)))
        at = (at + len(row) + by.randrange(8191)) % 8191
    return out


def two(rows, kind, n):
    """The two pictures of a kind."""
    mean, grain = None if kind.startswith("day") else DARK, GRAIN if "grain" in kind else 0
    first = lit(rows, mean, grain, 100 * n)
    return first, first if kind in ("day", "dark", SAME) else lit(rows, mean, grain, 100 * n + 1)


def made(folder, kinds):
    """[(the room's number, {kind: its two pictures})]"""
    out = []
    for n, one in enumerate(json.loads((HERE / "empty.json").read_text(encoding="utf-8"))["pictures"], 1):
        if n not in OTHER_BY_NOW:
            rows = rows_of(one, folder)
            out.append((n, {kind: tuple(jpeg(shown, folder, f"e{n}-{kind.replace(', ', '-').replace(' ', '-')}-{at}") for at, shown in enumerate(two(rows, kind, n))) for kind in kinds}))
    return out


def add(sums, kind, holds):
    sums[kind] += 1
    sums[kind, "missing" if holds is None else "yes" if holds else "no"] += 1


def run(shown, ask):
    sums, took, failed = collections.Counter(), [], 0
    for n, kinds in shown:
        order = list(kinds)
        for kind in order[n % len(order):] + order[:n % len(order)]:
            began = time.monotonic()
            try:
                answer, failed = ask(question("now", True), WORDS, kinds[kind]), 0
            except (OSError, KeyError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return sums, took
                time.sleep(20)
                continue
            took.append(time.monotonic() - began)
            holds = what_it_says("again", answer)
            add(sums, kind, holds)
            print(f"e{n} · {kind} · {'?' if holds is None else 'YES' if holds else 'no'} · {' / '.join(line.strip() for line in answer.splitlines() if line.strip())[:700]}", flush=True)
    return sums, took


def verdict(sums):
    if any(sums[kind] < MANY - 1 for kind in KINDS):
        return "too few answers: no verdict"
    found = lambda kind: sums[kind, "yes"]
    worst = lambda kind: MANY - sums[kind, "no"]
    if worst("day") > 1:
        return f"it finds something in {worst('day')} of {MANY} at worst by day, in the same picture twice: the question dreams of itself, no verdict"
    if found("dark, grainy") < 4:
        return "these pictures don't show the fault: nothing is proven"
    if worst("dark") <= 1 and found("dark, grainy") - worst("dark") >= 4:
        return "it's the grain"
    if worst("dark, grainy") - found("dark") <= 2:
        return "it's the dark"
    return "both have a part in it: no verdict"


def show(sums, took=()):
    print("\n| kind | something found | can't be read |\n|---|---:|---:|")
    for kind in (*KINDS, SAME):
        if sums[kind]:
            print(f"| {kind} | {sums[kind, 'yes']} of {sums[kind]} | {sums[kind, 'missing']} |")
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}")
    said = verdict(sums)
    print(f"\n**{said}**")
    return said


def reread(lines):
    """The sums of a print, by the marks as they stand in it now."""
    sums = collections.Counter()
    for line in lines:
        found = re.match(rf"^e\d+ · ({'|'.join((*KINDS, SAME))}) · (YES|no|\?) · ", line)
        if found:
            add(sums, found[1], {"YES": True, "no": False, "?": None}[found[2]])
    return sums


def test():
    rows = [bytes([200, 120, 40] * 310)] * 30
    mean = lambda some: sum(map(sum, some)) / sum(map(len, some))
    for kind in (*KINDS, SAME):
        first, second = two(rows, kind, 3)
        assert (first == second) is (kind in ("day", "dark", SAME)), kind
        assert abs(mean(first) - mean(second)) < 1 and abs(mean(first) - (120 if kind.startswith("day") else DARK)) < 3, kind
    assert two(rows, "day", 1)[0] == rows
    assert two(rows, "dark, grainy", 3)[0] == nobody_there.night(rows, DARK, 300)
    shown = [(n, {kind: (kind,) * 2 for kind in (*KINDS, SAME)}) for n in range(1, MANY + 1)]

    def lamp(silent=(), **dreams):
        left, quiet = collections.Counter({kind.replace("_", ", "): many for kind, many in dreams.items()}), collections.Counter(silent)

        def ask(prompt, said, both):
            kind = both[0]
            if quiet[kind] > 0:
                quiet[kind] -= 1
                return "I'm sorry, I can't help with that."
            left[kind] -= 1
            return "changed: yes\nthing: new, a cup\nwho: no\ndoing: no\nseen: A desk." if left[kind] >= 0 else "changed: no"
        return ask
    word = lambda silent=(), **dreams: show(run(shown, lamp(silent, **dreams))[0])
    assert word(dark_grainy=6) == word(dark_grainy=6, dark=1) == word(dark_grainy=6, day=1) == "it's the grain"
    assert word(dark_grainy=6, dark=5) == word(dark_grainy=6, dark=4) == "it's the dark"
    assert word(dark_grainy=6, dark=2) == "both have a part in it: no verdict"
    assert "nothing is proven" in word(dark_grainy=3) and "dreams of itself" in word(dark_grainy=6, day=2)
    # Silence proves nothing, whichever way it would lean.
    assert word(["dark", "dark"], dark_grainy=6) == "both have a part in it: no verdict"
    assert word(["dark, grainy"], dark_grainy=6, dark=4) == "both have a part in it: no verdict"
    assert "dreams of itself" in word(["day", "day"], dark_grainy=6)
    assert "too few" in show(run(shown[:10], lamp(dark_grainy=6))[0])
    heard = io.StringIO()
    with contextlib.redirect_stdout(heard):
        sums, _ = run(shown, lamp(dark_grainy=6, dark=1))
    lines = heard.getvalue().splitlines()
    assert reread(lines) == sums
    assert "nothing is proven" in verdict(reread([line.replace("dark, grainy · YES", "dark, grainy · no") for line in lines]))


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
    given.add_argument("--also-same", action="store_true")
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--read", type=pathlib.Path)
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if given.read:
        return print(show(reread(given.read.read_text(encoding="utf-8").splitlines())) and "")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="grain-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = made(folder, (*KINDS, SAME) if given.also_same else KINDS)
    print(f"{len(shown)} rooms, {sum(len(kinds) for _, kinds in shown)} calls", flush=True)
    if given.dry:
        return print(folder)
    show(*run(shown, asked))
    print("\nBy the words alone. A reader puts wrong marks right in this print, and `--read` says the verdict.")


if __name__ == "__main__":
    sys.exit(main())
