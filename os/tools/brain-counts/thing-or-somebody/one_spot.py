#!/usr/bin/env python3
"""One look at one spot: shown nothing but the spot that is unlike what it remembers, cut out of both pictures, does our Qwen say what is different there? (L on #13392, 1 January; `all_at_once.py` missed, print 4716: the box in one half was lost as the cup came in the other)

    URL=… KEY=… python3 -B one_spot.py           420 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B one_spot.py --from PRINT
    python3 -B one_spot.py --dry FOLDER          makes the pictures and asks nobody
    python3 -B one_spot.py --test

The rooms, people and drawn things are those of `all_at_once.py`: fifteen free recordings, 22 s between the two stills. The window is two fifths of the picture wide, about the thing. The page is `one_spot.md`.

| case | the window | right |
|---|---|---|
| cup, box | about it: it has come | new, that thing |
| cup gone, box gone | about it: it is gone | gone, that thing |
| screen | about it: it is lit now | changed, or new, that thing |
| still | about the screen, dark both times; the newer one cut 2 of 100 beside, as a laying is never exact | nothing, or somebody |
| person | about their face; they alone have moved | nothing, or somebody |

Each two times, in two ways: `small`, both cut from pictures 320 wide, as the lamp keeps the older ones; `large`, both from 800 wide.

**Bars, before any call, for each way by itself; `small` is taken if it holds, else `large`:**
- the thing named and how: at least 135 of 150 *(today's whole look, shown one change alone: 125 of 153, print 4716)* · missed both times: at most 3 of 75
- a thing where nothing but a shift was, or they alone moved: at most 3 of 60
- the answer, by the middle, at most 120 letters
- more than 4 of 420 without an answer: no verdict
**What it can't show:** our own room, a thing laid down behind a hand, and whether the spot is the right one: that's the room's memory."""
import argparse, collections, concurrent.futures, json, pathlib, re, statistics, sys, tempfile, time, urllib.error  # noqa: E401

import all_at_once as whole
import apart
import in_fields
from apart import BOX_DRAWN, SMALL, WIDE, asked, drawn, pictures
from in_fields import beside, still

PAGE = in_fields.HERE / "one_spot.md"
WAYS, ROUNDS, AT_ONCE, SHARE, ASIDE = ("small", "large"), 2, 4, .4, .02
# In parts of the picture: the middle of what is drawn there.
BOX, SCREEN, CUP, FACE = (.112, .86), (.3625, .86), (.92, .915), (.5, .4)
CUP_SHAPES = beside(whole.CUP_DRAWN, 640)
CASES = {"cup": (("new",), "cup", CUP), "box": (("new",), "box", BOX), "cup gone": (("gone",), "cup", CUP), "box gone": (("gone",), "box", BOX), "screen": (("changed", "new"), "screen", SCREEN), "still": ((), None, SCREEN), "person": ((), None, FACE)}
LINE = re.compile(r"^spot · ([a-z ]+) · (\S+) · (small|large) · (\d) · (YES|no|\?) · (\d+) letters · ")


def shapes(case, newer):
    if case in ("cup", "cup gone"):
        return CUP_SHAPES if newer == (case == "cup") else []
    if case in ("box", "box gone"):
        return BOX_DRAWN if newer == (case == "box") else []
    return {"screen": beside(apart.LIT if newer else apart.DARK, 190), "still": beside(apart.DARK, 190)}.get(case, [])


def window(middle, aside=0.0):
    """The cut as `pictures._shrunk` takes it, kept within the picture."""
    return {"at": [min(1.0, max(0.0, (one + move - SHARE / 2) / (1 - SHARE))) for one, move in zip(middle, (aside, 0.0))], "share": SHARE}


def cut(rows, way, middle, aside, folder, name):
    if way == "small":
        rows = [bytes(row) for row in pictures._shrunk(WIDE, len(rows), rows, {"at": [.5, .5], "share": 1.0}, SMALL)]
    wide = len(rows[0]) // 3
    rows = [bytes(row) for row in pictures._shrunk(wide, len(rows), rows, window(middle, aside), SMALL)]
    plain, ready = folder / f"{name}.bmp", folder / f"{name}.jpg"
    pictures._write_bmp(plain, rows)
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", "75", plain, "--out", ready)
    plain.unlink()
    return in_fields.base64.b64encode(ready.read_bytes()).decode()


def room(job):
    """(name, {(case, way): (the older cut, the newer one)}) of one recording."""
    number, one, folder = job
    own = folder / f"room-{number}"
    own.mkdir(exist_ok=True)
    first, second, two = still(one, 0, own), still(one, 1, own), {}
    for case, (_, _, middle) in CASES.items():
        both = drawn(first, shapes(case, False)), drawn(second, shapes(case, True))
        for way in WAYS:
            two[case, way] = tuple(cut(rows, way, middle, ASIDE if case == "still" and n else 0.0, own, f"{number}-{case.replace(' ', '-')}-{way}-{n}") for n, rows in enumerate(both))
    return str(number), two


def rooms(folder):
    """Every third recording, three at a time: some half a minute."""
    every = json.loads((in_fields.HERE / "all.json").read_text(encoding="utf-8"))["stills"]
    with concurrent.futures.ProcessPoolExecutor(3) as many:
        return list(many.map(room, [(number, one, folder) for number, one in enumerate(every, 1) if number % 3 == 0]))


def read(answer):
    """What stands behind the label of the last line that has it, or None."""
    lines = [found[1].strip().strip('"') for line in answer.splitlines() if (found := re.match(r"\W*spot\W*?:\s*(.*)$", line, re.I))]
    return lines[-1] if lines else None


def mark(case, answer):
    """YES: a change of the case's kind named, and in the last two cases any thing at all."""
    spot = read(answer)
    if spot is None:
        return "?"
    how, name, _ = CASES[case]
    parts = [(re.findall(r"\w+", part.lower())[:1] or [""], part) for part in spot.split(";")]
    if name is None:
        return "YES" if any(first[0] in ("new", "gone", "changed", "moved") for first, _ in parts) else "no"
    return "YES" if any(first[0] in how and whole.NAMES[name][1].search(part) for first, part in parts) else "no"


def run(shown, ask):
    page, ended = PAGE.read_text(encoding="utf-8").strip(), []
    jobs = [(name, case, way, n, two[case, way]) for n in range(ROUNDS) for name, two in shown for case in CASES for way in (WAYS if n else WAYS[::-1])]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(page, *job[4])
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (name, case, way, n, _), answer in zip(jobs, many.map(one, jobs)):
            if not answer:
                print(f"no answer: {case} {name}, {way} {n}", flush=True)
                continue
            lines.append(f"spot · {case} · {name} · {way} · {n} · {mark(case, answer)} · {len(answer)} letters · {' / '.join(answer.split(chr(10)))[:260]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines, len(jobs)


def verdict(lines, many=420):
    got = {(case, name, way, int(n)): (said, int(letters)) for case, name, way, n, said, letters in (found.groups() for found in map(LINE.match, lines) if found)}
    count = lambda way, cases: sum(said == "YES" for (case, _, w, _), (said, _) in got.items() if w == way and case in cases)  # noqa: E731
    things, calm = [case for case, (how, *_) in CASES.items() if how], [case for case, (how, *_) in CASES.items() if not how]
    print("\n| | small | large |\n|---|---:|---:|")
    for case in CASES:
        print(f"| {case}{': a thing all the same' if case in calm else ''}, of 30 | {count('small', [case])} | {count('large', [case])} |")
    letters = {way: statistics.median([long for (_, _, w, _), (_, long) in got.items() if w == way] or [0]) for way in WAYS}
    print(f"| couldn't be read | {sum(said == '?' for (_, _, w, _), (said, _) in got.items() if w == 'small')} | {sum(said == '?' for (_, _, w, _), (said, _) in got.items() if w == 'large')} |\n| letters, middle | {letters['small']:.0f} | {letters['large']:.0f} |")
    out = {}
    for way in WAYS:
        named, dreams = count(way, things), count(way, calm)
        never = [f"{name} {case}" for case, name in sorted({key[:2] for key in got if key[0] in things}) if not any(got.get((case, name, way, n), ("",))[0] == "YES" for n in range(ROUNDS))]
        if many < 420 or many - len(got) > 4:
            out[way] = f"no verdict: {many - len(got)} of {many} without an answer"
        else:
            misses = [what for what, missed in ((f"{named} of 150 named", named < 135), (f"{len(never)} of 75 never", len(never) > 3), (f"{dreams} of 60 a thing that isn't", dreams > 3), ("too long", letters[way] > 120)) if missed]
            out[way] = "MISSED: " + "; ".join(misses) if misses else "HELD"
        print(f"\n**{way}: {out[way]}** · named {named} of 150, dreamt {dreams} of 60 · never: {', '.join(never) or 'none'}")
    return out


def test():
    assert mark("box gone", 'spot: gone, a red gift box at the left; somebody, they lean back') == "YES" and mark("box gone", "spot: new, a red box") == "no" and mark("box", "I see a box.") == "?"
    assert mark("still", "spot: nothing") == mark("person", "**spot:** somebody, they talk") == "no" and mark("still", "spot: moved, the box") == "YES" and mark("screen", 'spot: "changed, the monitor shows lines"') == "YES"
    for _, _, (x, y) in CASES.values():
        for at, middle in zip(window((x, y))["at"], (x, y)):
            left = at * (1 - SHARE)
            assert 0 <= left <= middle <= left + SHARE <= 1.0001, middle
    assert window(CASES["still"][2], ASIDE)["at"][0] - window(CASES["still"][2])["at"][0] > .03, "at the picture's edge nothing would be shifted"
    assert shapes("cup", True) and not shapes("cup", False) and shapes("box gone", False) and not shapes("box gone", True) and shapes("still", True) == shapes("still", False)
    shown = [(str(n), {(case, way): ((n, case), way) for case in CASES for way in WAYS}) for n in range(15)]
    right = {"cup": "new, a yellow mug", "box": "new, a red box", "cup gone": "gone, the cup", "box gone": "gone, the box", "screen": "changed, the screen", "still": "nothing", "person": "somebody, they talk"}

    def lamp(fault=""):
        def ask(_, older, way):
            n, case = older
            if way == "small" and (fault == "blind" and case == "cup" or fault == "four" and case == "box" and n < 4 or fault == "dreams" and case == "still" and n < 2):
                return "spot: " + ("moved, the box" if case == "still" else "nothing")
            return "spot: " + right[case] + (", " + "at the left " * 12 if fault == "long" and way == "small" else "")
        return ask
    for fault, word in (("", "HELD"), ("blind", "120 of 150"), ("four", "4 of 75 never"), ("dreams", "4 of 60"), ("long", "too long")):
        out = verdict(*run(shown, lamp(fault)))
        assert word in out["small"] and out["large"] == "HELD", (fault, out)
    assert verdict(run(shown, lamp())[0][:400])["small"].startswith("no verdict")
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        return print(sum(len(two) for _, two in rooms(given.dry)) * ROUNDS, "calls")
    if not apart.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        verdict(*run(rooms(pathlib.Path(made)), asked))


if __name__ == "__main__":
    main()
