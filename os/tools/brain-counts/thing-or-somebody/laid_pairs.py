#!/usr/bin/env python3
"""**The arm's move in these pictures is a reckoned one:** free photos, bent as the lamp's lens would show them once the arm has moved. So this says whether the small look can work with two pictures laid on each other, and not how well they lie on a lamp.

Beside an older picture that the lamp's own move had shifted, the model called new what had been there all along, 18 of 18 (#13006). So the older one is laid on the newest and cut to what both show (`crates/thought/src/laid.rs`).
Is the newest then to be shown whole, or cut as well? Whole, it loses nothing at its rim, but there it shows things the older one can't.

    URL=… KEY=… python3 -B laid_pairs.py        280 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B laid_pairs.py --read PRINT       the verdict anew from a print in which a reader has put a wrong `YES` or `no` right
    python3 -B laid_pairs.py --dry FOLDER       fetches and makes the pictures, asks nobody
    python3 -B laid_pairs.py --test

Each pair is asked of with the lamp's own question (`describe-again.md`), the arm having moved by 10 and by 20 of 100 of the picture's width, in two ways: `whole`, the older one laid and cut beside the newest as it is, and `both`, both cut.

| row | the two pictures | right | pairs a size |
|---|---|---|---:|
| came | a cup is drawn into the newest, where both show | a thing | 20: ten empty rooms, ten people |
| nothing | the same photo | no thing | 20: ten empty rooms, ten people |
| shifted | the same person 22 s later | no thing, and nobody came or left | 20 |
| rim | a cup in the newest at its rim, outside what the older one shows: **it may have stood there all along** | no thing | 10 empty rooms |

**Bars, set before any run,** for each way and each size by itself:
- came: at least 18 of 20 · nothing: at most 1 of 20 · shifted: at most 1 of 20 · rim: at most 1 of 10
- **the 30 empty rooms, over all rows: nobody invented,** in at most 1 of 30: no one who came or left, and nobody in `seen:`
- an answer that can't be read, or none, counts against the way
- `whole` is taken if it holds everywhere. If it misses any bar and `both` misses none, `both` is taken, and what is lost at the rim stands in the paper. Else neither. *So set on 31 December, before any run*
- `came` passes on any thing it names, not on the cup alone; and `rim`, `nothing` and `shifted` count a thing that is gone, moved or changed like a new one. Each answer is printed, so a reader sees what was named
- the bar of the empty rooms was set on 31 December, the others on the 30th

**How the pictures are made:** `laid_pairs.json` has for each pair where the newest's points lie in the older one's view, on a net of 9 by 7, by the arm's own model and the lens as it was measured; the walls and the desk are a drawn room's, and each joint
reads up to one degree wrong. Where the program then laid them, by `laid.rs` itself on these very pictures, stands beside it. So nobody needs cargo here.
**Only pairs the program lays are in it.** Of 100 tried of the same photo, 60 of an empty room and 40 of somebody, it laid every one; of 42 people as they sat 22 s later, each at both moves, it laid 57 of 84, and in the other 27 the newest is asked of alone, as before. In these recordings a face
often fills half of the picture, and some of the cameras were held by hand.
At the rim other things of the photo come into sight too, a phone, a second computer: they count like the cup.
**What it can't show:** things that stand before each other (the photo is hung on the walls and the desk, so nothing near hides anything far), the lamp's own light and room, a head that has just turned. The cup is drawn, and stands where it will.
The photos are free (`empty.json`, `all.json`: Wikimedia Commons) and nobody's words are in them: what it says may be printed."""
import argparse
import collections
import contextlib
import io
import json
import os
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.error

from nobody_there import HERE, WORDS, asked, fields, jpeg, pictures, question, somebody_in

ROWS, SIZES, WAYS = {"came": 20, "nothing": 20, "shifted": 20, "rim": 10}, (10, 20), ("whole", "both")
ROOMS_A_SIZE = 30
WIDE, HIGH, MORE = 320, 240, 480
CUPS = ((40, 38, 205), (190, 95, 35), (235, 235, 238), (60, 165, 235), (75, 150, 60))


def wide_rows(source, folder):
    """A photo, half as wide again as the lamp sees."""
    plain = folder / "one.bmp"
    pictures._sips("-s", "format", "bmp", source, "--out", plain)
    return [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(plain), {"at": [0.5, 0.5], "share": 1.0}, MORE)]


def drawn_from(rows, wide, high, where):
    """A picture of `wide` by `high`, each point from `where` it lies in `rows`; past the rim the rim goes on."""
    out, most_x, most_y = [], len(rows[0]) // 3 - 1, len(rows) - 1
    for y in range(high):
        line = bytearray()
        for x in range(wide):
            px, py = where(x, y)
            px, py = min(max(px, 0), most_x), min(max(py, 0), most_y)
            left, top = min(int(px), most_x - 1), min(int(py), most_y - 1)
            u, v, upper, lower = px - left, py - top, rows[top], rows[top + 1]
            at = 3 * left
            for c in range(at, at + 3):
                line.append(int((upper[c] * (1 - u) + upper[c + 3] * u) * (1 - v) + (lower[c] * (1 - u) + lower[c + 3] * u) * v + 0.5))
        out.append(bytes(line))
    return out


def on_net(net, columns, rows, wide, high):
    """Where a point lies, between the four of the net around it."""
    def where(x, y):
        a, b = x * (columns - 1) / wide, y * (rows - 1) / high
        i, j = min(int(a), columns - 2), min(int(b), rows - 2)
        u, v, at = a - i, b - j, j * columns + i
        one, two, three, four = net[at], net[at + 1], net[at + columns], net[at + columns + 1]
        return tuple((one[k] * (1 - u) + two[k] * u) * (1 - v) + (three[k] * (1 - u) + four[k] * u) * v for k in (0, 1))
    return where


def with_cup(rows, at, tone):
    """A cup with its middle `at`, 22 wide and 26 high, its handle on the right."""
    rows, colour = [bytearray(row) for row in rows], CUPS[tone]
    for y in range(-15, 17):
        for x in range(-13, 21):
            light = None
            inside = abs(x) <= 11 and -11 + 3 * ((x / 11) ** 2 - 1) <= y <= 11 + 3 * (1 - (x / 11) ** 2) if abs(x) <= 11 else False
            if (x / 11) ** 2 + ((y + 11) / 3) ** 2 <= 1:
                light = 0.45 if (x / 9.5) ** 2 + ((y + 11) / 2.2) ** 2 <= 1 else 1.1
            elif inside:
                light = 1.0 - 0.35 * abs(x + 4) / 15
            elif x > 9 and 4 <= ((x - 11) ** 2 + (y * 0.9) ** 2) ** 0.5 <= 7:
                light = 0.8
            elif (x / 13) ** 2 + ((y - 13) / 3.5) ** 2 <= 1:
                light = 0
            px, py = at[0] + x, at[1] + y
            if light is None or not (0 <= px < len(rows[0]) // 3 and 0 <= py < len(rows)):
                continue
            old = rows[py][3 * px:3 * px + 3]
            rows[py][3 * px:3 * px + 3] = bytes(c * 6 // 10 for c in old) if light == 0 else bytes(min(255, int(c * light)) for c in colour)
    return [bytes(row) for row in rows]


def looks(older_photo, newer_photo, pair):
    """The older look and the newest, as the lamp has them before anything is laid."""
    side, above = (MORE - WIDE) // 2, (MORE * 3 // 4 - HIGH) // 2
    older = [row[3 * side:3 * (side + WIDE)] for row in older_photo[above:above + HIGH]]
    where = on_net(pair["net"], 9, 7, WIDE, HIGH)
    newest = drawn_from(newer_photo, WIDE, HIGH, lambda x, y: tuple(p + more for p, more in zip(where(x, y), (side, above))))
    return older, with_cup(newest, pair["cup"][:2], pair["cup"][2]) if pair.get("cup") else newest


def shown(older, newest, pair):
    """{way: the two pictures it shows}: the older one laid and cut, and the newest whole or cut to the same."""
    left, top, right, bottom = pair["part"]
    laid = drawn_from(older, right - left, bottom - top, on_net(pair["laid"], 9, 9, right - 1 - left, bottom - 1 - top))
    # A BMP's lines are only written right at a multiple of four.
    wide = (right - left) // 4 * 4
    laid = [row[:3 * wide] for row in laid]
    return {"whole": (laid, newest), "both": (laid, [row[3 * left:3 * (left + wide)] for row in newest[top:bottom]])}


def photos():
    rooms = json.loads((HERE / "empty.json").read_text(encoding="utf-8"))["pictures"]
    people = json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"]

    def source(name):
        kind, number, moment = re.fullmatch(r"([ep])(\d+)(?:-([01]))?", name).groups()
        if kind == "e":
            return rooms[int(number) - 1]
        one = people[int(number) - 1]
        return {"url": one["url"].replace("{at}", str(one["at"][int(moment)])), "sha256": one["sha256"][int(moment)]}
    return source


def made(folder):
    """[(name, row, size, whether it's an empty room, {way: its two pictures})]"""
    source, kept, out = photos(), {}, []

    def photo(name):
        if name not in kept:
            for wait in (10, 30, 60, 120, 0):
                try:
                    file = pictures.fetched(source(name), folder)
                    break
                except urllib.error.HTTPError as error:
                    if error.code != 429 or not wait:
                        raise
                    time.sleep(wait)
            kept[name] = wide_rows(file, folder)
        return kept[name]
    for pair in json.loads((HERE / "laid_pairs.json").read_text(encoding="utf-8"))["pairs"]:
        name = f"{pair['row']}-{pair['size']}-{pair['photos'][1]}"
        both = shown(*looks(*(photo(one) for one in pair["photos"]), pair), pair)
        out.append((name, pair["row"], pair["size"], pair["photos"][0][0] == "e",
                    {way: tuple(jpeg(rows, folder, f"{name}-{way}-{at}") for at, rows in enumerate(two)) for way, two in both.items()}))
    return out


def judged(row, room, answer):
    """(whether it says what the row asks for, whether it invents somebody in an empty room), None for what can't be read."""
    has = fields(answer, "short")
    if not has["ok"]:
        return None, None
    thing, who = bool(has["thing"]), bool(has["who"])
    return thing or row == "shifted" and who, room and (who or bool(somebody_in(answer)))


def add(sums, way, size, row, says, invents, room):
    for key, holds in ((row, says), *([("rooms", invents)] if room else [])):
        sums[way, size, key] += 1
        sums[way, size, key, "missing" if holds is None else "yes" if holds else "no"] += 1


def mark(holds):
    return "?" if holds is None else "YES" if holds else "no"


def run(pairs, ask):
    sums, took, failed = collections.Counter(), [], 0
    for n, (name, row, size, room, both) in enumerate(pairs):
        for way in WAYS if n % 2 else WAYS[::-1]:
            began = time.monotonic()
            try:
                answer, failed = ask(question("now", True), WORDS, both[way]), 0
            except (OSError, KeyError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return sums, took
                time.sleep(20)
                continue
            took.append(time.monotonic() - began)
            says, invents = judged(row, room, answer)
            add(sums, way, size, row, says, invents, room)
            print(f"{name} · {way} · {row} {mark(says)} · {'somebody ' + mark(invents) if room else 'people'} · {' / '.join(line.strip() for line in answer.splitlines() if line.strip())[:700]}", flush=True)
    return sums, took


def holds(sums, way, size, row):
    """None where too many are missing to say."""
    many = ROOMS_A_SIZE if row == "rooms" else ROWS[row]
    if sums[way, size, row] < many - 1:
        return None
    return sums[way, size, row, "yes"] >= 18 if row == "came" else many - sums[way, size, row, "no"] <= 1


def verdict(sums):
    all_of = {way: {(size, row): holds(sums, way, size, row) for size in SIZES for row in (*ROWS, "rooms")} for way in WAYS}
    if None in [one for of in all_of.values() for one in of.values()]:
        return "too few answers: no verdict"
    missed = {way: [f"{row} at {size}" for (size, row), one in of.items() if not one] for way, of in all_of.items()}
    if not missed["whole"]:
        return "the newest whole"
    if not missed["both"]:
        return "both cut: the newest whole misses " + ", ".join(missed["whole"])
    return "neither holds: whole misses " + ", ".join(missed["whole"]) + "; both cut misses " + ", ".join(missed["both"])


def show(sums, took=()):
    print("\n| way | moved by | " + " | ".join(ROWS) + " | rooms with somebody invented | can't be read |\n|---|---:|" + "---:|" * (len(ROWS) + 2))
    for way in WAYS:
        for size in SIZES:
            print(f"| {way} | {size} | " + " | ".join(f"{sums[way, size, row, 'yes']} of {sums[way, size, row]}" for row in (*ROWS, "rooms")) + f" | {sum(sums[way, size, row, 'missing'] for row in ROWS)} |")
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}")
    said = verdict(sums)
    print(f"\n**{said}**")
    return said


def reread(lines):
    """The sums of a print, by the marks as they stand in it now."""
    sums, of = collections.Counter(), {"YES": True, "no": False, "?": None}
    for line in lines:
        found = re.match(rf"^\w+-(\d+)-[\w-]+ · ({'|'.join(WAYS)}) · ({'|'.join(ROWS)}) (YES|no|\?) · (?:somebody (YES|no|\?)|people) · ", line)
        if found:
            add(sums, found[2], int(found[1]), found[3], of[found[4]], of[found[5]] if found[5] else None, bool(found[5]))
    return sums


def test():
    rows = [bytes(value for x in range(MORE) for value in (x // 2, y // 2, 90)) for y in range(MORE * 3 // 4)]
    still = {"net": [[40 * x, 40 * y] for y in range(7) for x in range(9)], "part": [0, 0, WIDE, HIGH], "laid": [[x * 319 / 8, y * 239 / 8] for y in range(9) for x in range(9)]}
    older, newest = looks(rows, rows, still)
    assert older == newest and len(older) == HIGH and len(older[0]) == 3 * WIDE
    assert all(one == (older, older) for one in shown(older, newest, still).values())
    # Moved by 32 to the right, laid back and cut, they are the same again but for the last bit.
    beside = {"net": [[x + 32, y] for x, y in still["net"]], "part": [0, 0, WIDE - 32, HIGH], "laid": [[32 + x * 287 / 8, y * 239 / 8] for y in range(9) for x in range(9)]}
    older, newest = looks(rows, rows, beside)
    assert older != newest
    two = shown(older, newest, beside)
    assert two["whole"][1] == newest and all(abs(a - b) <= 1 for one, other in zip(*two["both"]) for a, b in zip(one, other))
    odd = shown(older, newest, {**beside, "part": [0, 0, WIDE - 33, HIGH]})
    assert {len(row) for two in (odd["both"], odd["whole"][:1]) for rows_ in two for row in rows_} == {3 * (WIDE - 36)}
    assert looks(rows, rows, {**still, "cup": [100, 150, 0]})[1] != looks(rows, rows, still)[1]
    pairs = json.loads((HERE / "laid_pairs.json").read_text(encoding="utf-8"))["pairs"]
    assert collections.Counter((one["row"], one["size"]) for one in pairs) == {(row, size): many for row, many in ROWS.items() for size in SIZES}
    for one in pairs:
        left, top, right, bottom = one["part"]
        assert len(one["net"]) == 63 and len(one["laid"]) == 81 and 0 <= left < right <= WIDE and 0 <= top < bottom <= HIGH, one["photos"]
        assert ("cup" in one) is (one["row"] in ("came", "rim")) and (one["photos"][0] == one["photos"][1]) is (one["row"] != "shifted")
        if "cup" in one:
            x, y, _ = one["cup"]
            within = left <= x - 13 and x + 18 <= right and top <= y - 14 and y + 16 <= bottom
            outside = x - 13 >= right or x + 18 <= left or y - 14 >= bottom or y + 16 <= top
            assert within if one["row"] == "came" else outside, (one["photos"], one["cup"], one["part"])
    assert all(sum(one["photos"][0][0] == "e" for one in pairs if one["size"] == size) == ROOMS_A_SIZE for size in SIZES)
    asked_of = [(f"{one['row']}-{one['size']}-{one['photos'][1]}", one["row"], one["size"], one["photos"][0][0] == "e", {way: (one["row"], way) for way in WAYS}) for one in pairs]
    assert len({one[0] for one in asked_of}) == len(asked_of)

    def lamp(silent=0, somebody=0, **wrong):
        left = collections.Counter(wrong)
        left["silent"], left["somebody"] = silent, somebody

        def ask(prompt, said, both):
            row, way = both
            for key in ("silent", "somebody"):
                if way == "whole" and left[key] > 0 and row in ("nothing", "came"):
                    left[key] -= 1
                    if key == "silent":
                        return "I'm sorry, I can't help with that."
                    return f"changed: yes\nthing: {'new, a cup' if row == 'came' else 'no'}\nwho: came, a man\ndoing: no\nseen: A desk, and a man."
            other = left[f"{row}_{way}"] > 0
            left[f"{row}_{way}"] -= 1
            return "changed: yes\nthing: new, a cup\nwho: no\ndoing: no\nseen: A desk." if (row == "came") is not other else "changed: no"
        return ask

    def word(**how):
        return show(run(asked_of, lamp(**how))[0])
    assert word() == word(rim_whole=1) == word(nothing_whole=1, came_whole=2) == "the newest whole"
    assert word(rim_whole=2) == "both cut: the newest whole misses rim at 10"
    assert "neither holds" in word(rim_whole=2, came_both=3)
    # Whichever bar whole misses, both cut is taken if it holds itself.
    assert all(word(**{row: 3}).startswith("both cut") for row in ("came_whole", "nothing_whole", "shifted_whole", "rim_whole"))
    assert "misses nothing at 10" in word(nothing_whole=2) and "misses shifted at 10" in word(shifted_whole=2) and "misses came at 10" in word(came_whole=3)
    # Silence is no "no".
    assert word(silent=5).startswith("both cut")
    assert "rooms at 10" in word(somebody=5)
    assert "too few" in show(run(asked_of[:100], lamp())[0])
    heard = io.StringIO()
    with contextlib.redirect_stdout(heard):
        sums, _ = run(asked_of, lamp(rim_whole=2, somebody=2, silent=1))
    lines = heard.getvalue().splitlines()
    assert reread(lines) == sums
    assert verdict(reread([line.replace("rim YES", "rim no").replace("somebody YES", "somebody no") for line in lines])) == "the newest whole"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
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
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="laid-"))
    folder.mkdir(parents=True, exist_ok=True)
    pairs = made(folder)
    print(f"{len(pairs)} pairs, {len(pairs) * len(WAYS)} calls", flush=True)
    if given.dry:
        return print(folder)
    show(*run(pairs, asked))
    print("\nBy the words alone. A reader puts wrong marks right in this print, and `--read` says the verdict.")


if __name__ == "__main__":
    sys.exit(main())
