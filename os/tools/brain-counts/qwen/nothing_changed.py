#!/usr/bin/env python3
"""The look is asked what changed where nothing has: how often does it say that something did? (`looks_beside.EYES`, way C)

    URL=… KEY=… python3 -B nothing_changed.py [--pictures FOLDER]     # 80 calls one at a time, some four minutes, on a Mac (`sips`)
    python3 -B nothing_changed.py --dry FOLDER                        # fetches the twenty photos and writes the pictures there, asks nobody
    python3 -B nothing_changed.py --test

In `six_changes.py` something changes at every step, so a look that always says "yes" loses nothing there by it. Here nothing does: twenty free photos (those of `looks_beside.py`), ten of people who do something and ten of desks, each twice
as the picture of a moment ago and the one of now. Between the two lies what the lamp's breath and its camera make: up to `BREATH` pixels to the side and up or down, and a shade of light. A person in a photo holds still, so what
"they did a moment ago" is what they do now.

**Each pair is asked two ways, in turns** (Mirror PM on #13196): `alike`, both 320 across, as the lamp's own look has them (`Describer::show`), and `small, large`, the newer one 800, as `six_changes.py` had them until print 4296. What is sharper in the second may pass for new.
`alike` decides whether the look is fit; `small, large` beside it says whether the size was the cause.

**Bar, before any run, for each way by itself: at most 2 of the 40 say that something changed,** by `changed: yes`, or by a thing under `new:`. A look without a `changed:` line can't be read by a program either: those are counted by themselves, and count against it as well.
*It can't show* a real head, whose picture also turns a little, nor a light that goes on. The photos are free and nobody's words are in it, so what it calls new is printed."""
import argparse
import json
import os
import pathlib
import random
import re
import sys
import tempfile

import looks_beside as beside

TIMES = 2
BREATH = 6
MOST = 2
WAYS = ("alike", "small, large")


def line(text, name):
    """What stands behind `name:`, however it is written: `New:`, `- new:`, `**new:**`. None without such a line."""
    found = re.search(rf"^[\W_]*{name}[\s*_]*:[ \t*_]*(.*)$", text or "", re.M | re.I)
    return found[1].strip().strip('"*_ ') if found else None


def nothing(words):
    return not words or bool(re.match(r"(nothing|none|no|n/a|-)\b|-$", words.lower()))


def says(text):
    """"calm", "changed", or "no line" where it can't be told."""
    changed, new = line(text, "changed"), line(text, "new")
    if changed is None:
        return "no line"
    return "calm" if changed.lower().startswith("no") and nothing(new) else "changed"


def moved(rows, right, down, lighter):
    """The photo a breath aside: what comes in at the edge is the edge's own pixel again."""
    table, high = bytes(min(255, value + lighter) for value in range(256)), len(rows)
    out = []
    for y in range(high):
        row = bytes(rows[min(high - 1, max(0, y - down))]).translate(table)
        if right > 0:
            row = row[:3] * right + row[:-3 * right]
        elif right < 0:
            row = row[-3 * right:] + row[-3:] * -right
        out.append(row)
    return out


def twenty():
    every = beside.photos()
    return [one for one in every if one["kind"] == "doing"] + [one for one in every if one["kind"] != "doing"][:10]


def pairs(folder):
    out, dice = [], random.Random(30)
    for one in twenty():
        rows = beside.there(lambda: beside.room(one, folder), one["id"])
        if rows is None:
            continue
        for n in range(TIMES):
            aside = dice.choice([-1, 1]) * dice.randint(1, BREATH), dice.randint(-BREATH, BREATH), dice.randint(0, 3)
            then = moved(rows, *aside)
            before = beside.jpeg(rows, 320, folder, f"{one['id']}-{n}-before")
            out.append((one, before, {way: beside.jpeg(then, wide, folder, f"{one['id']}-{n}-now-{wide}") for way, wide in zip(WAYS, (320, beside.WIDE))}))
    return out


def run(made, ask=beside.call):
    """{way: how many say that something changed, or can't be read}; None for a way with too few answers."""
    told = {way: {"people": [], "desks": []} for way in WAYS}
    for n, (one, before, now) in enumerate(made):
        kind = "people" if one["kind"] == "doing" else "desks"
        for way in WAYS[n % 2:] + WAYS[:n % 2]:
            try:
                text = ask(beside.look(before, now[way]), 0.3, 300)[2]
            except beside.BREAKS as why:
                print(f"{one['id']}, {way}: {type(why).__name__} {getattr(why, 'code', '')}, left out", flush=True)
                continue
            word = says(text)
            told[way][kind].append(word)
            if word != "calm":
                print(f"- {one['id']}, {way}, {word}: " + " · ".join(part.strip() for part in text.splitlines()[:3] if part.strip()), flush=True)
    print("\n| nothing has changed | looks | says that something did | no `changed:` line |\n|---|---:|---:|---:|")
    for way, kinds in told.items():
        for kind, words in kinds.items():
            print(f"| {way}, {kind} | {len(words)} | {words.count('changed')} | {words.count('no line')} |")
    out = {}
    for way, kinds in told.items():
        words = kinds["people"] + kinds["desks"]
        wrong = len(words) - words.count("calm")
        out[way] = wrong if len(words) >= 36 else None
        print(f"\n**{way}: {wrong} of {len(words)}, at most {MOST}: " + ("too few, no verdict" if out[way] is None else "held" if wrong <= MOST else "MISSED") + "**")
    return out


def test():
    assert says("changed: no\nnew: nothing\nhands: they type") == says("**Changed:** No\n**New:** Nothing.") == says("changed: no\nnew:\nhands: x") == "calm"
    assert says("Changed: yes\nNew: a cup") == says("changed: no\nnew: a cup on the left") == says("- changed: yes") == "changed"
    assert says("There: a desk\nNew: nothing") == says("") == "no line"
    rows = [bytes(range(y, y + 12)) for y in range(4)]
    assert moved(rows, 0, 0, 0) == rows and all(len(row) == 12 for row in moved(rows, 3, -2, 1) + moved(rows, -2, 2, 0))
    assert moved(rows, 1, 0, 0)[0] == bytes([0, 1, 2]) + rows[0][:-3] and moved(rows, -1, 0, 0)[0] == rows[0][3:] + rows[0][-3:] and moved(rows, 0, 1, 0)[1] == rows[0]
    some = twenty()
    assert len(some) == 20 and sum(one["kind"] == "doing" for one in some) == 10
    made = [(one, "s", dict(zip(WAYS, ("s", "large")))) for one in some for _ in range(TIMES)]
    calm, stirred = "changed: no\nnew: nothing", "changed: yes\nnew: a cup"
    assert run(made, lambda *_: (0.1, 0.5, calm)) == {"small, large": 0, "alike": 0}
    # A look that takes what is sharper for new: only where the newer one is large.
    sharper = lambda messages, *_: (0.1, 0.5, stirred if "base64,large" in json.dumps(messages) else calm)
    assert run(made, sharper) == {"small, large": 40, "alike": 0}
    assert run(made[:30], lambda *_: (0.1, 0.5, calm)) == {"small, large": None, "alike": None}
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--pictures", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    folder = given.dry or given.pictures or pathlib.Path(tempfile.mkdtemp(prefix="nothing-changed-"))
    folder.mkdir(exist_ok=True)
    if given.dry:
        print(len(pairs(folder)), "pairs of 40, each two ways")
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    run(pairs(folder))
    return None


if __name__ == "__main__":
    main()
