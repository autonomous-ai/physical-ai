#!/usr/bin/env python3
"""The small look holds two pictures against each other, and nobody's picture goes to our Qwen beside somebody else's. A face without a name often gets another number, and then the older picture goes and nothing can be found (Reviewer 1, 8224095118
on #13196). The PM's way to keep the promise whole (8224738839, 1): the older picture goes with the people in it painted over. **Are the things still found?**

    URL=… KEY=… python3 -B people_painted.py      118 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B people_painted.py --test

Pictures and cases as in `in_fields.py`, whose numbers for the same question with nothing painted over are print 4509: somebody only moved (43) · a box came (15), is gone (30), a screen is lit (15), the box stands elsewhere (15). In the older picture everybody is one
plain grey from the top of their head to the lower edge (`people.json`), and the question says so in one sentence.

**Bars, set before any run,** those that the door's question held in print 4509:
- somebody only moved: a thing in 4 of 43 at most. *A grey patch that's told as a thing is one*
- named: came, lit and elsewhere 13 of 15 each, gone 24 of 30; and how, 9 of 10 of these
- can be read: 49 of 50
All held: the promise can stand as it was, and nobody has to change it, as far as the lamp has a box for everybody. One missed: it can't be done so.
Beside it, without a bar: how much of each older picture is grey, and how many finds are lost where the thing itself was painted over. *Those are lost by the way itself: whoever sits behind a cup takes it along.*
**The kindest case.** The boxes are the Mac's own finder of people, over whole bodies. The lamp has a box for each face, and a body's points for one person alone (`humans/bodies/tracked`): of whoever sits with their back to it, or second beside somebody, it has none, and
such a picture would have to go as today. *What `who:` says is counted for nothing here:* with the older people grey everybody came, so the program would have to take that from the eyes. The recordings are free and nobody's words are in it: what it says may be printed."""
import argparse
import collections
import json
import os
import pathlib
import statistics
import sys
import tempfile
import time
import urllib.error

import in_fields
from in_fields import BOX_DRAWN, CASES, DARK, HERE, LIT, THINGS, WIDE, beside, drawn, fields, jpeg, still, wanted

ASKED = ("moved", *THINGS)
GREY = bytes((128, 128, 128))
SAYS = "In the older picture everybody is painted over in plain grey. That grey is nothing that was there: it is no thing, and what stands in its place now is not new for that."


def question():
    whole = (HERE / "fields_short.md").read_text(encoding="utf-8").strip()
    begin, rest = whole.split("\nAnswer in five lines", 1)
    return f"{begin} {SAYS}\nAnswer in five lines{rest}"


def painted(rows, boxes):
    rows = [bytearray(row) for row in rows]
    for left, top, right, _ in boxes:
        left, right = (min(max(round(x * WIDE), 0), WIDE) for x in (left, right))
        for y in range(max(round(top * len(rows)), 0), len(rows)):
            rows[y][3 * left:3 * right] = GREY * (right - left)
    return [bytes(row) for row in rows]


def hidden(plain, thing, over):
    """The share of what is drawn into `thing` and not in `plain` that is painted over in `over`."""
    drew = [(x, y) for y, (a, b) in enumerate(zip(plain, thing)) if a != b for x in range(WIDE) if a[3 * x:3 * x + 3] != b[3 * x:3 * x + 3]]
    return sum(over[y][3 * x:3 * x + 3] == GREY for x, y in drew) / len(drew) if drew else 0


def rooms(folder):
    """(name, the cases asked of it, {case: (older, newer)}, the cases whose place is mostly grey, how much of the first still is grey)"""
    every, boxes = json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"], json.loads((HERE / "people.json").read_text(encoding="utf-8"))
    for n, one in enumerate(every, 1):
        cases = [case for case in ASKED if wanted(n, case)]
        if not cases:
            continue
        first, second = (still(one, which, folder) for which in (0, 1))
        make = {"first": lambda: first, "second": lambda: second, "first box": lambda: drawn(first, BOX_DRAWN), "second box": lambda: drawn(second, BOX_DRAWN), "first dark": lambda: drawn(first, DARK), "second lit": lambda: drawn(second, LIT),
                "second right": lambda: drawn(second, beside(BOX_DRAWN))}
        shown, under = {}, set()
        for case in cases:
            older, newer = CASES[case]
            over = painted(make[older](), boxes[f"{n}-{older.split()[0]}"])
            shown[case] = (jpeg(over, folder, f"{n}-{case}-older"), jpeg(make[newer](), folder, f"{n}-{case}-newer"))
            if case in THINGS and hidden(first, drawn(first, BOX_DRAWN), painted(first, boxes[f"{n}-{older.split()[0]}"])) > 0.5:
                under.add(case)
        grey = sum(row[3 * x:3 * x + 3] == GREY for row in painted(first, boxes[f"{n}-first"])[::10] for x in range(0, WIDE, 10)) / (len(first[::10]) * len(range(0, WIDE, 10)))
        yield str(n), cases, shown, under, grey


def run(shown, ask):
    prompt, sums, took, failed = question(), collections.Counter(), [], 0
    for name, cases, two, under, _ in shown:
        for case in cases:
            began = time.monotonic()
            try:
                answer, failed = ask(prompt, *two[case]), 0
            except (OSError, KeyError, ValueError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return sums, took
                time.sleep(20)
                continue
            took.append(time.monotonic() - began)
            has = fields(answer, "short")
            named = bool(in_fields.apart.DRAWN.search(has["thing"]))
            sums[case] += 1
            sums["read"] += has["ok"]
            sums["answers"] += 1
            sums[case, "a thing"] += bool(has["thing"])
            sums[case, "named"] += named
            sums[case, "how"] += named and case in THINGS and has["how"] == THINGS[case]
            sums[case, "under"] += case in under
            sums[case, "under, named"] += case in under and named
            print(f"{name} · {case}{' · painted over' if case in under else ''} · {'read' if has['ok'] else 'NOT READ'} · {has['how'] or 'no thing'} · {has['thing'][:160]}", flush=True)
    return sums, took


def show(sums, took=(), grey=()):
    print("\n| case | a thing | named | of | of these its place painted over | and named |\n|---|---:|---:|---:|---:|---:|")
    for case in ASKED:
        print(f"| {case} | {sums[case, 'a thing']} | {sums[case, 'named'] if case in THINGS else ''} | {sums[case]} | {sums[case, 'under']} | {sums[case, 'under, named']} |")
    if grey:
        print(f"\nof an older picture {statistics.median(grey):.0%} is grey in the middle, {max(grey):.0%} at most")
    if took:
        print(f"{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}")
    named, how = (sum(sums[case, what] for case in THINGS) for what in ("named", "how"))
    whole = sums["moved"] >= 40 and sums["gone"] >= 28 and all(sums[case] >= 14 for case in ("came", "lit", "shifted"))
    bars = {"somebody only moved, and a thing": sums["moved", "a thing"] <= 4, **{f"{case}, named": sums[case, "named"] >= (24 if case == "gone" else 13) for case in THINGS}, "how, where it's named": how * 10 >= named * 9 and named > 0,
            "could be read": sums["read"] * 50 >= sums["answers"] * 49}
    print("\n" + "\n".join(f"- {bar}: {'held' if held else '**MISSED**'}" for bar, held in bars.items()))
    word = "too few answers" if not whole else "**held: the promise can stand**" if all(bars.values()) else "missed"
    print(f"\n{word}")
    return word, [bar for bar, held in bars.items() if not held]


def test():
    asks = question()
    assert SAYS in asks and asks.replace(f" {SAYS}", "") == (HERE / "fields_short.md").read_text(encoding="utf-8").strip()
    white = [bytes([255] * 3 * WIDE)] * 600
    over = painted(white, [[0.5, 0.25, 1.1, 0.5]])
    assert over[149] == white[0] and over[150][3 * 400:] == GREY * 400 == over[599][3 * 400:] and over[150][:3 * 400] == white[0][:3 * 400]
    box = drawn(white, BOX_DRAWN)
    assert hidden(white, box, painted(box, [[0.0, 0.0, 0.5, 1.0]])) == 1 and hidden(white, box, painted(box, [[0.5, 0.0, 1.0, 1.0]])) == 0 == hidden(white, white, over)
    boxes = json.loads((HERE / "people.json").read_text(encoding="utf-8"))
    assert all(boxes[f"{n}-{which}"] and all(0 <= left < right <= 1 and 0 <= top < 1 for left, top, right, _ in boxes[f"{n}-{which}"]) for n in range(1, 46) for which in ("first", "second"))
    shown = [(str(n), cases, {case: (case, "") for case in cases}, {"gone"} if n < 5 else set(), 0.5) for n in range(1, 46) if (cases := [case for case in ASKED if wanted(n, case)])]
    assert sum(len(one[1]) for one in shown) == 118

    def lamp(fault="", times=99):
        left = [times]

        def ask(prompt, older, _):
            says = f"{THINGS[older]}, a red box" if older in THINGS else "no"
            if older == fault and left[0]:
                left[0] -= 1
                says = {"moved": "gone, a grey shape", "gone": "new, a red box"}.get(older, "no")
            return f"changed: yes\nthing: {says}\nwho: came, somebody\ndoing: they talk\nseen: x"
        return ask
    word = lambda *how: show(run(shown, lamp(*how))[0])
    assert word() == word("moved", 4) == word("came", 2) == ("**held: the promise can stand**", [])
    assert word("moved", 5) == ("missed", ["somebody only moved, and a thing"]) and word("lit", 3) == ("missed", ["lit, named"]) and word("gone", 9) == ("missed", ["how, where it's named"])
    assert show(run(shown[:20], lamp())[0])[0] == "too few answers"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
    given.add_argument("--dry", type=pathlib.Path)
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="people-painted-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = list(rooms(folder))
    print(f"{len(shown)} rooms, {sum(len(one[1]) for one in shown)} calls", flush=True)
    if given.dry:
        return print(folder, f"{statistics.median(one[4] for one in shown):.0%} grey in the middle;", {case: sum(case in one[3] for one in shown) for case in THINGS}, "painted over")
    show(*run(shown, in_fields.apart.asked), [one[4] for one in shown])


if __name__ == "__main__":
    sys.exit(main())
