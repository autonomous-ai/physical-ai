#!/usr/bin/env python3
"""A thought is only asked once something has changed. Told by a look of its own what that is, and given no picture: does it name the one thing that changed, does it make up nothing, and does it wonder about something else the next time? (`looks_beside.py`, way C; the PM, 8212028704 on #13196)

    URL=… KEY=… python3 -B six_changes.py --key FILE [--pictures FOLDER]     # five desks, six changes at each, two ways: 90 calls one at a time, some five minutes, on a Mac (`sips`). FILE gets which is which
    python3 -B six_changes.py --marks FILE FILE --key FILE                   # the two readers' lines against the key: the verdict
    python3 -B six_changes.py --dry FOLDER                                   # the pictures alone, asks nobody
    python3 -B six_changes.py --test

`looks_beside.py --rows` asked ten thoughts before a photo in which nine times nothing had changed. The look found something new in it all the same, and the thought built a story on that. A lamp that asks only when something is new meets no such row. Here there is **one true small change behind each thought**, and the look is asked only then.
Each desk is a free film whose camera stands still (`six_changes.json`, by second and checksum), so that somebody's **hands** really do something else: twice. In between a thing that's drawn into it is put down, another one too, the first is moved, the second taken away. In what order, a die says that knows no desk. Each picture lies a breath beside the last.
- `today`: the thought gets the picture before and the newest
- `told`: the look gets those two, both small, and says six lines; the thought gets the lines and no picture. *Until print 4296 it got the newest large, as no look on the lamp does: what is only sharper in one of the two can pass for new (Mirror PM, 30 Dec)*
Each way has its own notes from its own last thought, as on the lamp.

**Bars, set before any run,** by two readers, each by themselves; a step counts as both say, and where they differ it counts against `told`:
| | of 30 |
|---|---|
| the look names the change | 27 |
| the look calls something else new, that isn't | 3 at most |
| the thought speaks of something that isn't there or didn't happen | `told` no more often than `today` |
| **it wonders about something else each time:** thoughts unlike all those before them at that desk (`what_it_sees.alike`) | `told` no more than 3 fewer than `today` |
Beside them, without a bar: how often the thought itself speaks of the change, hands apart from things; and the seconds.
Fewer than 27 whole steps: no verdict. *It can't show* the lamp's own room and light, a long day behind the thought, or a change that nobody drew. The things are drawn, so they look put in; both ways see the same.
Nobody's words are in it: photos and thoughts may be printed."""
import argparse
import collections
import contextlib
import io
import json
import pathlib
import random
import re
import sys
import tempfile

import looks_beside as beside
import what_it_sees as sees
from looks_beside import HERE, HIGH, WIDE, field

WAYS = ("today", "told")
CHANGES = ("put", "hands", "put too", "moved", "hands", "taken")
AGO = 40        # seconds since the last thought: a gate lets one begin only now and then


def order(dice):
    """The six in some order that can happen: nothing is moved or taken away before it was put there, and the hands' two don't follow each other."""
    while True:
        some = dice.sample(CHANGES, len(CHANGES))
        if some.index("put") < some.index("moved") and some.index("put too") < some.index("taken") and ("hands", "hands") not in zip(some, some[1:]):
            return some


def play(desk, dice):
    """[(what changed, in words; its kind; which second of the film; {thing: where})], the first of them how it is before anything changes."""
    first, second = desk["things"]
    seconds, places = iter(desk["seconds"]), desk["places"]
    now, lies, out = next(seconds), {}, []
    out.append(("", "", now, {}))
    for what in order(dice):
        if what == "hands":
            now, words = next(seconds), "the hands do something else, with what they hold"
        elif what == "put":
            lies, words = {**lies, first: places[0]}, f"{first} is there now, {desk['where'][0]}"
        elif what == "put too":
            lies, words = {**lies, second: places[1]}, f"{second} is there now, {desk['where'][1]}"
        elif what == "moved":
            lies, words = {**lies, first: places[2]}, f"{first} lies somewhere else now: {desk['where'][2]}, not {desk['where'][0]}"
        else:
            lies, words = {thing: at for thing, at in lies.items() if thing != second}, f"{second} is gone"
        out.append((words, what, now, dict(lies)))
    return out


def desks(folder, seed=30):
    """[(the desk, its play, [(small, large) of each step])]"""
    out, dice = [], random.Random(seed)
    for desk in json.loads((HERE / "six_changes.json").read_text(encoding="utf-8")):
        steps = play(desk, dice)
        rows = {}
        for picture in desk["pictures"]:
            one = {"id": desk["id"], "pictures": [picture]}
            got = beside.there(lambda: still(one, folder), f"{desk['id']}, second {picture['second']}")
            if got is None:
                break
            rows[picture["second"]] = got
        if len(rows) < len(desk["pictures"]):
            print(f"{desk['id']}: left out", flush=True)
            continue
        made = []
        for n, (_, _, second, lies) in enumerate(steps):
            now = [bytearray(row) for row in beside.later(rows[second], n)]
            for thing, at in lies.items():
                beside.draw(now, at, thing)
            made.append((beside.jpeg(now, 320, folder, f"{desk['id']}-{n}-small"), beside.jpeg(now, WIDE, folder, f"{desk['id']}-{n}")))
        out.append((desk, steps, made))
    return out


def still(one, folder):
    """One second of a free film as rows of the lamp's size. `looks_beside.clip` fetches and checks it, and leaves the rows' picture in the folder."""
    beside.clip(one, folder)
    plain = folder / "six.bmp"
    beside.pictures._sips("-s", "format", "bmp", folder / f"{one['id']}-{one['pictures'][0]['second']}.jpg", "--out", plain)
    rows = beside.pictures._shrunk(*beside.pictures._read_bmp(plain), {"at": (0.5, 0.5), "share": 1.0}, WIDE)
    plain.unlink()
    assert len(rows) == HIGH and len(rows[0]) == 3 * WIDE
    return rows


def asked(before, now, words, was, notes):
    """The thought's messages, with a last thought as long ago as the picture before."""
    messages = beside.thought(before, now, words, was, notes, AGO)
    said = messages[-1]["content"]
    part = said if isinstance(said, str) else said[0]["text"]
    assert part.count("last step (2 s ago)") == 1
    part = part.replace("last step (2 s ago)", f"last step ({AGO} s ago)")
    messages[-1]["content"] = part if isinstance(said, str) else [{"type": "text", "text": part}, *said[1:]]
    return messages


def one_desk(desk, steps, made, ask):
    """[{way: {thought, s}, look, look s}] of the six, each way with its own notes; None if a call never came."""
    out, last = [], {way: ("", "") for way in WAYS}
    # How it is before anything changes: both have thought about it once, so that nothing in it is new to them.
    for way in WAYS:
        words = ask(beside.look(made[0][0], made[0][0]), 0.3, 300)[2] if way == "told" else None
        text = ask(asked(made[0][0], made[0][1], words, "", ""), 1.0)[2]
        last[way] = field(text, "seeing"), notes(text)
    for n in range(1, len(steps)):
        row, before, now = {}, made[n - 1][0], made[n][1]
        small = made[n][0]      # as on the lamp (`Describer::show`): the look has both small, the thought the newest large
        for way in WAYS[n % 2:] + WAYS[:n % 2]:
            words = None
            if way == "told":
                _, row["look s"], words = ask(beside.look(before, small), 0.3, 300)
                row["look"] = words
            was, noted = last[way]
            _, whole, text = ask(asked(before, now, words, was, noted), 1.0)
            last[way] = field(text, "seeing"), notes(text)
            row[way] = {"thought": field(text, "thought"), "s": whole}
        out.append(row)
    return out


def notes(text):
    said = field(text, "my notes")
    return "" if said.lower().strip(" .") in ("nothing", "none") else said.replace('"', "'")


def others(thoughts):
    """How many are unlike all those before them; one without words is none."""
    had, n = [], 0
    for one in map(sees.bag, thoughts):
        n += bool(one) and not any(sees.alike(one, before) for before in had)
        had.append(one)
    return n


def run(made, ask, key, dice=None):
    rows, dice = [], dice or random.Random()
    for desk, steps, pictures in made:
        try:
            rows.append((desk, steps, one_desk(desk, steps, pictures, ask)))
        except beside.BREAKS as why:
            print(f"{desk['id']}: {type(why).__name__} {getattr(why, 'code', '')}, left out", flush=True)
    steps = [(desk, *what, row) for desk, plan, six in rows for what, row in zip(plan[1:], six)]
    if not steps:
        print("no desk came whole: nothing to say")
        return None
    new = {way: sum(others([row[way]["thought"] for row in six]) for _, _, six in rows) for way in WAYS}
    print(f"{len(steps)} steps at {len(rows)} desks\n\n| | wonders about something else, of {len(steps)} | seconds, in the middle | nine in ten |\n|---|---:|---:|---:|")
    for way in WAYS:
        took = [row[way]["s"] for *_, row in steps]
        print(f"| {way} | {new[way]} | {beside.middle(took):.2f} | {beside.nine(took):.2f} |")
    took = [row["look s"] for *_, row in steps]
    print(f"| *the look before `told`* | | {beside.middle(took):.2f} | {beside.nine(took):.2f} |")
    print("""
## For the two readers

One line for each step, with nothing between the marks but blanks: `number L A B`, as `7 +x - x`.
**L, the look's words:** `+` if they name what changed, `-` if not; and an `x` behind it if they call something else new that isn't. How it's worded doesn't matter, nor a thing's wrong colour.
**A and B, two thoughts:** `+` if it speaks of the change, `-` if not; and an `x` behind it if it speaks of something as so that isn't there or didn't happen. A question, a guess or a memory is none.
""")
    kept = {}
    for n, (desk, words, kind, second, _, row) in enumerate(steps, 1):
        if n == 1 or steps[n - 2][0] is not desk:
            print(f"\n**{desk['id']}**, {desk['page']}, begins at second {desk['seconds'][0]}")
        ways = dice.sample(WAYS, 2)
        kept[str(n)] = {"A": ways[0], "B": ways[1], "kind": kind}
        print(f"\n{n}. **{words}**" + (f" *(second {second})*" if kind == "hands" else ""))
        print("   L: " + " · ".join(line.strip() for line in row["look"].splitlines() if line.strip()))
        for letter, way in zip("AB", ways):
            print(f"   {letter}: {row[way]['thought'] or '(no thought)'}")
    key.write_text(json.dumps({"steps": kept, "new": new}))
    print(f"\nWhich is which lies in {key.name}, and nowhere in here.")
    return new


def marks(file):
    out = {}
    for line in file.read_text(encoding="utf-8").splitlines():
        if one := re.fullmatch(r"\s*(\d+)\.?\s+([+-]x?)\s+([+-]x?)\s+([+-]x?)\s*", line):
            if one[1] in out:
                sys.exit(f"{file.name}: step {one[1]} stands there twice")
            out[one[1]] = dict(zip("LAB", one.groups()[1:]))
    return out


def verdict(both, key):
    steps, told = key["steps"], collections.Counter()
    for reader in both:
        if missing := sorted(set(steps) - set(reader), key=int):
            sys.exit("no mark for step " + ", ".join(missing))
    apart = 0
    for n, one in steps.items():
        way = {one["A"]: "A", one["B"]: "B"}
        ours = [{"look": reader[n]["L"], **{name: reader[n][letter] for name, letter in way.items()}} for reader in both]
        apart += ours[0] != ours[1]
        kind = "hands" if one["kind"] == "hands" else "things"
        told["of", kind] += 1
        # Where they differ it counts against `told`: a change isn't named, something is made up; and `today` made up nothing.
        told["look", kind] += all("+" in mark["look"] for mark in ours)
        told["look x"] += any("x" in mark["look"] for mark in ours)
        told["told", kind] += all("+" in mark["told"] for mark in ours)
        told["today", kind] += any("+" in mark["today"] for mark in ours)
        told["told x"] += any("x" in mark["told"] for mark in ours)
        told["today x"] += all("x" in mark["today"] for mark in ours)
    of, new = len(steps), key["new"]
    print(f"{of} steps, the two readers differ in {apart}\n\n| speaks of the change | things, of {told['of', 'things']} | hands, of {told['of', 'hands']} | says what isn't so |\n|---|---:|---:|---:|")
    for name in ("look", *WAYS):
        print(f"| {name} | {told[name, 'things']} | {told[name, 'hands']} | {told[name + ' x']} |")
    held = {
        "the look names the change": told["look", "things"] + told["look", "hands"] >= 27,
        "calls nothing else new": told["look x"] <= 3,
        "makes up no more than today": told["told x"] <= told["today x"],
        f"wonders about something else ({new['told']} beside {new['today']})": new["told"] >= new["today"] - 3,
    }
    if of < 27:
        print("\ntoo few whole steps: no verdict")
        return None
    print("\n" + " · ".join(f"{name}: {'held' if ok else 'MISSED'}" for name, ok in held.items()))
    return held


def test():
    dice = random.Random(1)
    for _ in range(200):
        some = order(dice)
        assert sorted(some) == sorted(CHANGES) and some.index("put") < some.index("moved") and some.index("put too") < some.index("taken")
    plan = json.loads((HERE / "six_changes.json").read_text(encoding="utf-8"))
    assert len(plan) == 5 and len({desk["id"] for desk in plan}) == 5
    for desk in plan:
        assert len(desk["seconds"]) == 3 and set(desk["seconds"]) == {one["second"] for one in desk["pictures"]} and len(desk["things"]) == 2 and len(desk["places"]) == len(desk["where"]) == 3, desk["id"]
        steps = play(desk, dice)
        assert len(steps) == 7 and [step[2] for step in steps if step[1] == "hands"] == desk["seconds"][1:]
        # Each step differs from the one before in one thing alone.
        for was, now in zip(steps, steps[1:]):
            assert (was[2] != now[2]) + len(set(map(str, was[3].items())) ^ set(map(str, now[3].items()))) == (2 if now[1] == "moved" else 1), now
    assert others(["a cup is there", "a cup is there now", "who left that pen", ""]) == 2
    told = asked("b", "n", "there: a desk", "a desk", "that box")
    shown = asked("b", "n", None, "a desk", "that box")
    assert "(40 s ago)" in told[-1]["content"] and len(shown[-1]["content"]) == 3 and "(40 s ago)" in shown[-1]["content"][0]["text"]

    def lamp(told_says):
        """Shown, it wonders about something else each time; told, it says what `told_says` gives."""
        n = [0]

        def ask(messages, heat=0.3, most=800):
            n[0] += 1
            if messages[0]["content"] == beside.EYES:
                assert messages[1]["content"][1:] == [beside.url("s"), beside.url("s")], "the look has both small"
                return 0.3, 0.9, "there: a desk\nthings: a cup\nnew: a red box\nodd: the cable"
            words = "".join(chr(97 + int(digit)) for digit in str(n[0]))
            says = told_says(words) if isinstance(messages[-1]["content"], str) else f"{words}q {words}w {words}e"
            return 0.3, 1.0, f"seeing: a desk\nthought: {says}\nmy notes: x\nactions: none"
        return ask
    made = [(desk, play(desk, dice), [("s", "l")] * 7) for desk in plan]
    with tempfile.TemporaryDirectory() as folder:
        key = pathlib.Path(folder, "key.json")
        assert run(made, lamp(lambda words: "where does that cable end"), key) == {"today": 30, "told": 5}
        same = json.loads(key.read_text())
        assert run(made, lamp(lambda words: f"{words}q {words}w {words}e"), key) == {"today": 30, "told": 30}
        good = json.loads(key.read_text())

        def reads(key, look="+", told="+", today="+", first=0):
            """A reader's file: these marks for the first `first` steps, and "+" for all others."""
            lines = []
            for n, one in key["steps"].items():
                mark = {"told": told, "today": today} if int(n) <= first else {"told": "+", "today": "+"}
                lines.append(f"{n} {look if int(n) <= first else '+'} {mark[one['A']]} {mark[one['B']]}")
            file = pathlib.Path(folder, "marks")
            file.write_text("\n".join(lines))
            return marks(file)
        fine = reads(good)
        assert all(verdict([fine, fine], good).values())
        # Each fault turns its own bar and no other: the same thought over and over, a look that names too little, one that calls too much new, a thought that makes things up.
        for n, (key_, one) in enumerate([(good, reads(good, look="-", first=4)), (good, reads(good, look="+x", first=4)), (good, reads(good, told="+x", first=1)), (same, reads(same))]):
            assert [ok for ok in verdict([one, one], key_).values()] == [k != n for k in range(4)], n
        assert all(verdict([reads(good, look="-", first=3)] * 2, good).values()) and all(verdict([reads(good, told="+x", today="+x", first=5)] * 2, good).values())
        # Where only one of them sees a fault it counts.
        assert not all(verdict([fine, reads(good, told="+x", first=1)], good).values())
        few = {**good, "steps": {n: one for n, one in good["steps"].items() if int(n) <= 24}}
        assert verdict([fine, fine], few) is None


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--key", type=pathlib.Path)
    given.add_argument("--marks", type=pathlib.Path, nargs=2)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--pictures", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        with contextlib.redirect_stdout(io.StringIO()):
            test()
        return print("ok")
    if given.dry:
        given.dry.mkdir(exist_ok=True)
        for desk, steps, _ in desks(given.dry):
            print(desk["id"], *(f"\n  {n}. {step[0]}" for n, step in enumerate(steps) if n))
        return None
    if not given.key:
        sys.exit("--key FILE says where which is which goes")
    if given.marks:
        return verdict([marks(file) for file in given.marks], json.loads(given.key.read_text()))
    if not beside.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.pictures or pathlib.Path(tempfile.mkdtemp(prefix="six-changes-"))
    return run(desks(folder), beside.call, given.key)


if __name__ == "__main__":
    main()
