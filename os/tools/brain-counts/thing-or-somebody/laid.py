#!/usr/bin/env python3
"""The lamp has breathed between its two pictures of one place, and somebody sits there. Does our Qwen find less that isn't there once the program has laid them on each other (`both.rs`), and is nothing lost by it?

Where the pictures lie has been measured (Quiet 2, Reviewer 5, Look-up and Light on #13270, 31 December); what the model makes of them only in an empty office and with six pairs of somebody (the PM, 8232410084). This asks it, with the page the lamp has (`describe-again.md`) and at its warmth.

    URL=... KEY=... python3 -B laid.py [--cases room,came]      499 calls, four at a time, or 304 of the two; behind a minute or two in which it makes the pictures, on a Mac (`sips`). A refusal ends it, and so do three failures in a row
    python3 -B laid.py --dry FOLDER             fetches and makes the pictures, and says how far off the laid ones lie; asks nobody
    python3 -B laid.py --test

**`--far`, 31 December, 11:50:** at 5, 8 and 10 %, with the room and the box alone, 436 calls. In the hour among people 16 of 34 thoughts about "a place" came as the head stood 5 to 10 % beside where it had looked before (`whose_new_place.py`), and from 5 % on that's another place to it (`SAME_PLACE`), of which it has no older picture.
Would the two be one place, could they be laid on each other? The program looks for no way farther than 9 points of 160 (`CELL`), here it's 17. The bars are the same, for each shift by itself.

The pictures are `in_fields.py`'s: two stills of a free recording with a standing camera, 22 s apart, of somebody who sits and talks. Each is cut to 700 by 525 out of 800 by 600, the second so much further to the side and up or down as the head would have gone, and made 320 wide, as the lamp's are.

**Only the 13 recordings whose camera stood still by itself** (`STILL`): in 30 of the 43 it had moved between the two stills, up to 8 points of 320 and more, which the lamp would know by its joints and nobody can tell the program here. Chosen by the picture's rim alone, before any call: of the points with an edge in the outer sixth
of each side, 100 at least, the most lie on each other at no more than one point's shift, and 6 of 10 unshifted. Each is asked with three ways to have gone, so 39 pairs are 39 pairs, of 13 people.

| case | shifted by | asked | right |
|---|---|---|---|
| moved: they only sat otherwise | 0 % | as they are, 39 | no thing, nobody came or left |
| | 2 % · 5 % of the width | as they are, and laid: 39 each | the same |
| came: a box was put there meanwhile | 2 % · 5 % | as they are, and laid: 26 each | the box, by name |

| room: things all over it and nobody there | 0 % | as they are, 40 | no thing, nobody came or left |
| | 2 % · 5 % | as they are, and laid: 40 each | the same |

**`room` since the first run (print 4601, 31 December, 4:43).** With somebody close by the shift made nothing up, 0 and 1 of 39 as they were, so there was nothing to mend in it; in the PM's office full of things it was 14 of 20. So here are 20 free photographs of rooms and desks full of things (`questions.json` of `see-count`, `ROOMS`), chosen by eye for that and for nobody in them, before any call. It's one photograph
cut twice, with a camera's grain of its own in each: nothing in it can be another. *All laid ones at 2 % of that run are void: 314 wide they were written crooked, a fault of `pictures._write_bmp`.*

**Laid** is `both.rs` of `c6fe85c948` written again here, with the joints' word a fifth short of the truth, as tests-9674's table of the lens has it (8232881110). Held against the program on 70 of these pairs: the same in 69, a point beside in one.
**A find** is what begins a thought on the lamp: `thing:` or `who:` says something. An answer that can't be read is none, and is counted apart.

**Bars, set before any call:**
1. *Does it show the fault at all?* For `moved` and for `room` each: as they are at 5 % at least six finds more than at 0 %. Else these pictures don't show it, and there is no verdict on 2
2. laid, at 2 % and at 5 % each: at most three finds more than at 0 %. *Is it more than 8 of 39 at 0 % already, something else than the shift dreams, and "held" says only that the shift is mended (Look-up)*
3. nothing is lost: the box is named, and as new, in at least 23 of 26 laid, at each shift, and in at most two fewer than as they are
4. readable: 49 of 50, each way
*It can't show* the lamp's own lens, light and grain, a head that rolls, nor somebody who comes or goes. At 0 % the lamp cuts nothing, so there is no laid one."""
import argparse
import base64
import collections
import concurrent.futures
import json
import math
import os
import pathlib
import random
import sys
import tempfile
import threading
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import apart  # noqa: E402
import in_fields  # noqa: E402
from apart import BOX_DRAWN, SMALL, drawn, pictures  # noqa: E402

PROMPT = apart.OS / "deploy/robots/lamp/thought/describe-again.md"
STILL = (3, 9, 12, 13, 16, 18, 25, 26, 31, 35, 40, 41, 42)
TURNS = {"moved": 3, "came": 2, "room": 2}
# Of `questions.json`: things all over it, and nobody.
ROOMS = ("colour-apple", "colour-walls", "colour-chair", "colour-sofa", "colour-room", "colour-seat", "dark-bunk", "dark-kitchen", "dark-bed", "dark-washer", "dark-window", "dark-desk", "dark-wine", "dark-keyboard", "where-keys-laptop", "where-glasses-laptop", "where-camera", "where-scissors-sewing", "where-scissors-cards", "none-keys-desk")
GRAIN = 4
SHIFTS, PART, FROM = (0, 2, 5), (700, 525), (50, 38)
FAR, FAR_CELL = (0, 5, 8, 10), 18
# Of `both.rs`: the smaller picture, how near a point's light must come, and how far the joints and the picture may be apart.
WIDE, HIGH, FITS, OFF, CELL = 160, 120, 5, 2, 10
STEPS = [round(255 * math.log1p(light / 30) / math.log1p(255 / 30)) for light in range(256)]
WHOLE = {"at": [0.5, 0.5], "share": 1.0}


def light(rows, across, down):
    """The green alone, the mean of `across` by `down` points each, in steps that are each the same part more."""
    green = [row[1::3] for row in rows]
    return [[STEPS[sum(green[y * down + v][x * across + u] for v in range(down) for u in range(across)) // (across * down)] for x in range(len(green[0]) // across)] for y in range(len(green) // down)]


def fits_best(older, newer, shifts):
    side, top, wide, high = max(abs(right) for right, _ in shifts), max(abs(down) for _, down in shifts), len(newer[0]), len(newer)

    def fit(right, down):
        lighter = [0] * 512
        for y in range(top, high - top, 2):
            theirs = older[y + down][side + right:wide - side + right:2]
            for ours, their in zip(newer[y][side:wide - side:2], theirs):
                lighter[256 + ours - their] += 1
        return max(sum((FITS + 1 - abs(at - FITS)) * n for at, n in enumerate(lighter[since:since + 2 * FITS + 1])) for since in range(512 - 2 * FITS))
    return min(shifts, key=lambda one: (-fit(*one), abs(one[0]) + abs(one[1])))


def lies(older, newer, near, off):
    """How far the older one lies beside the newer, in points of theirs; `near`: where the joints say, in points of the smaller picture."""
    point = max(1, len(newer[0]) // 3 // WIDE), max(1, len(newer) // HIGH)
    ways = lambda at: range(max(at - off, 1 - CELL), min(at + off, CELL - 1) + 1)  # noqa: E731
    small = fits_best(light(older, *point), light(newer, *point), [(right, down) for right in ways(near[0]) for down in ways(near[1])])
    finer = lambda n: range(max(small[n] * point[n] - point[n], (near[n] - off) * point[n]), min(small[n] * point[n] + point[n], (near[n] + off) * point[n]) + 1)  # noqa: E731
    return fits_best(light(older, 1, 1), light(newer, 1, 1), [(right, down) for right in finer(0) for down in finer(1)])


def cut(older, newer, shift):
    """Both, each cut to what the other shows too."""
    (right, down), wide, high = shift, len(newer[0]) // 3, len(newer)
    part = lambda rows, left, top: [row[3 * left:3 * (left + wide - abs(right))] for row in rows[top:top + high - abs(down)]]  # noqa: E731
    return part(older, max(right, 0), max(down, 0)), part(newer, max(-right, 0), max(-down, 0))


def written(rows, folder, name, quality):
    plain, ready = folder / f"{name}.bmp", folder / f"{name}.jpg"
    pictures._write_bmp(plain, [bytes(row) for row in rows])
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", quality, plain, "--out", ready)
    plain.unlink()
    return ready


def seen(ready):
    """What the program has of it: the points of the JPEG."""
    plain = ready.with_suffix(".seen.bmp")
    pictures._sips("-s", "format", "bmp", ready, "--out", plain)
    rows = pictures._read_bmp(plain)[2]
    plain.unlink()
    return [bytes(row) for row in rows]


def gone(number, share):
    """How far the head goes for a recording, in points of the 700: to either side and up or down, by turns."""
    across = round(PART[0] * share / 100)
    return across * (-1) ** number, round(across * 0.4) * (-1) ** (number // 2)


def begins(move):
    """Where the older one is cut from. As far as the margins let it from the middle; the farther ones want both margins."""
    return tuple(at if 0 <= at + by <= most - part else (most - part - by) // 2 for at, by, most, part in zip(FROM, move, (800, 600), PART))


def farther():
    global SHIFTS, CELL
    SHIFTS, CELL = FAR, FAR_CELL


def grained(rows, seed):
    """A camera's grain, the same for the three colours of a point."""
    draw = random.Random(seed)
    out = []
    for row in rows:
        line = bytearray(row)
        for x in range(0, len(line), 3):
            by = round(draw.gauss(0, GRAIN))
            line[x:x + 3] = bytes(min(255, max(0, value + by)) for value in line[x:x + 3])
        out.append(bytes(line))
    return out


def pair(rows, turn, share, folder, name, grain=False):
    """(the older one, the newer one, each as a JPEG; the same laid; how far off they lie then, in points of 320)."""
    move, out = gone(turn, share), []
    # Has the head not gone, both are of where it would have gone to: so there are as many pairs of that, too.
    first = begins(gone(turn, share or SHIFTS[-1]))
    for which, (x, y) in zip(("older", "newer"), ((0, 0), move) if share else (gone(turn, SHIFTS[-1]),) * 2):
        left, top = first[0] + x, first[1] + y
        part = [row[3 * left:3 * (left + PART[0])] for row in rows[which][top:top + PART[1]]]
        small = pictures._shrunk(*PART, part, WHOLE, SMALL)
        out.append(written(grained(small, f"{name}-{which}") if grain else small, folder, f"{name}-{which}", 75))
    if not share:
        return out, None, None
    older, newer = map(seen, out)
    truth = [by * SMALL / PART[0] for by in move]
    # The joints fall a fifth short, and two points of the picture are one of the smaller one.
    shift = lies(older, newer, tuple(round(by * 0.8 / 2) for by in truth), OFF)
    laid = [written(one, folder, f"{name}-{which}-laid", 90) for which, one in zip(("older", "newer"), cut(older, newer, shift))]
    return out, laid, max(abs(a - b) for a, b in zip(shift, truth))


def all_pairs(folder, chosen=tuple(TURNS)):
    """[(case, share, how, its number, the two JPEGs)], and how far off each laid pair lies."""
    every, asks, off = json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"], [], collections.defaultdict(list)
    box = in_fields.beside(BOX_DRAWN, 100)
    asked_of = json.loads((apart.OS / "tools/see-count/questions.json").read_text(encoding="utf-8"))
    asked_of = {one["id"]: one["picture"] for one in (asked_of if isinstance(asked_of, list) else asked_of["questions"]) if "picture" in one}
    of = [(number, ("moved", "came")) for number in STILL] + [(100 + at, ("room",)) for at in range(len(ROOMS))]
    for number, cases in of:
        cases = [case for case in cases if case in chosen]
        if not cases:
            continue
        if cases == ["room"]:
            plain = folder / "room.bmp"
            pictures._sips("-s", "format", "bmp", pictures.fetched(asked_of[ROOMS[number - 100]], folder), "--out", plain)
            first = second = [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(plain), WHOLE, in_fields.WIDE)]
        else:
            first, second = (in_fields.still(every[number - 1], which, folder) for which in (0, 1))
        for case, share, turn in ((case, share, turn) for case in cases for share in SHIFTS[case == "came":] for turn in range(TURNS[case])):
            as_it_is, laid, by = pair({"older": first, "newer": drawn(second, box) if case == "came" else second}, number + turn, share, folder, f"{number}-{case}-{share}-{turn}", case == "room")
            asks.append((case, share, "as it is", number, as_it_is))
            if laid:
                asks.append((case, share, "laid", number, laid))
                off[case, share].append(by)
    return asks, off


def judged(case, answer):
    """(readable, a find, the box by its name) of one answer."""
    has = in_fields.fields(answer, "short")
    find = bool(has["thing"] or has["who"]) and has["ok"]
    return has["ok"], find, find and has["how"] == "new" and bool(apart.DRAWN.search(has["thing"]))


def run(asks, ask):
    prompt, sums, stop, in_a_row, lock = PROMPT.read_text(encoding="utf-8").strip(), collections.Counter(), threading.Event(), [0], threading.Lock()

    def one(which):
        case, share, how, number, two = which
        if stop.is_set():
            return
        try:
            answer = ask(prompt, *(base64.b64encode(path.read_bytes()).decode() for path in two))
        except (OSError, KeyError, ValueError) as error:
            with lock:
                in_a_row[0] += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if in_a_row[0] == 3 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    stop.set()
            return
        readable, find, named = judged(case, answer)
        said = in_fields.read(answer)
        with lock:
            in_a_row[0] = 0
            key = case, share, how
            sums[key, "of"] += 1
            sums[key, "ok"] += readable
            sums[key, "find"] += find
            sums[key, "named"] += named
            print(f"{number} · {case} · {share} % · {how} · {'a find' if find else 'none' if readable else 'NOT READABLE'} · " + " · ".join(f"{label}: {said[label]}" for label in ("changed", "thing", "who") if said.get(label)), flush=True)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        list(pool.map(one, asks))
    return sums, stop.is_set()


def verdict(sums, wanted):
    """[(what, the word)]; `wanted`: how many asks of each were to be made."""
    n = lambda key, what: sums[key, what]  # noqa: E731
    lacks = [key for key, many in wanted.items() if n(key, "of") < many * 0.95]
    if lacks:
        return [("no verdict", "answers are missing: " + ", ".join(f"{case} {share} % {how}" for case, share, how in lacks))]
    out = []
    for case in ("moved", "room"):
        if (case, 0, "as it is") not in wanted:
            continue
        at_rest = n((case, 0, "as it is"), "find")
        shows = n((case, 5, "as it is"), "find") >= at_rest + 6
        out.append((f"1. {case}: these pictures show the fault", "yes" if shows else "no, and so 2 says nothing"))
        for share in SHIFTS[1:]:
            laid = n((case, share, "laid"), "find")
            out.append((f"2. {case}, laid at {share} %: {laid} finds, at rest {at_rest}", ("held" if laid <= at_rest + 3 else "MISSED") if shows else "no verdict"))
    for share in SHIFTS[1:] if ("came", SHIFTS[1], "laid") in wanted else ():
        laid, plain = (n(("came", share, how), "named") for how in ("laid", "as it is"))
        out.append((f"3. the box at {share} %: laid {laid}, as it is {plain}", "held" if laid >= 23 and laid >= plain - 2 else "MISSED"))
    for how in ("as it is", "laid"):
        ok, of = (sum(count for (key, name), count in sums.items() if name == what and key[2] == how) for what in ("ok", "of"))
        out.append((f"4. readable, {how}: {ok} of {of}", "held" if ok * 50 >= of * 49 else "MISSED"))
    return out


def show(sums, wanted):
    print("\n| case | shifted by | | asked | a find | the box named | not readable |\n|---|---:|---|---:|---:|---:|---:|")
    for key in wanted:
        case, share, how = key
        print(f"| {case} | {share} % | {how} | {sums[key, 'of']} | {sums[key, 'find']} | {sums[key, 'named'] if case == 'came' else ''} | {sums[key, 'of'] - sums[key, 'ok']} |")
    print()
    for what, word in verdict(sums, wanted):
        print(f"- {what}: **{word}**")


def how_many(asks):
    out = collections.Counter((case, share, how) for case, share, how, *_ in asks)
    return dict(sorted(out.items(), key=lambda one: (tuple(TURNS).index(one[0][0]), one[0][1:])))


def test():
    # A room of many things, seen 6 to the right and 4 down of where it was, a tenth lighter; and somebody before it who leans over by 20.
    def room(right, down, them, more=1.0):
        rows = []
        for y in range(240):
            row = bytearray()
            for x in range(320):
                u, v = x + right + 40, y + down + 40
                value = 40 + 18 * ((u // 23 * 7 + v // 17 * 13) % 11)
                if them <= u < them + 90 and v > 100:
                    value = 20 if (u - them) // 30 % 2 else 220
                row += bytes([min(255, int(value * more))] * 3)
            rows.append(bytes(row))
        return rows
    older, newer = room(0, 0, 120), room(6, 4, 140, 1.1)
    assert lies(older, newer, (2, 1), OFF) == (6, 4), lies(older, newer, (2, 1), OFF)
    two = cut(older, newer, (6, 4))
    assert {(len(one[0]) // 3, len(one)) for one in two} == {(314, 236)} and two[0][0][:30] == older[4][18:48] and two[1][0][:30] == newer[0][:30]
    two = cut(older, newer, (-6, -4))
    assert two[0][0][:30] == older[0][:30] and two[1][0][:30] == newer[4][18:48]
    # Never off the picture, and never further from the joints than it may.
    assert all(abs(a - 2 * b) <= 4 for a, b in zip(lies(older, room(16, -14, 60), (-8, 8), OFF), (-8, 8)))
    assert len({gone(n, 5) for n in range(3, 6)}) == 3 and all(0 <= at + by <= most - part for n in range(4) for at, by, most, part in zip(FROM, gone(n, 5), (800, 600), PART))
    assert [gone(n, 5) for n in range(4)] == [(35, 14), (-35, 14), (35, -14), (-35, -14)]
    wanted = {("moved", 0, "as it is"): 39, **{("moved", share, how): 39 for share in (2, 5) for how in ("as it is", "laid")}, **{("came", share, how): 26 for share in (2, 5) for how in ("as it is", "laid")}}
    room_too = {**wanted, **{("room", share, how): 40 for share, how in ((0, "as it is"), (2, "as it is"), (2, "laid"), (5, "as it is"), (5, "laid"))}}
    quiet = "changed: yes\nthing: no\nwho: no\ndoing: they talk\nseen: Somebody at a desk."
    dream, box = quiet.replace("thing: no", "thing: moved, the grey mouse, to the left"), quiet.replace("thing: no", "thing: new, a red box, in front")
    assert [judged("moved", text) for text in ("changed: no", quiet, dream, box, "I see somebody.", quiet.replace("who: no", "who: came, a man"))] == [(True, False, False), (True, False, False), (True, True, False), (True, True, True), (False, False, False), (True, True, False)]

    def sums(rest=2, five=20, laid=3, named=26, lost=0, fails=0, missing=0, wanted=wanted):
        out = collections.Counter()
        for key, many in wanted.items():
            case, share, how = key
            out[key, "of"], out[key, "ok"] = many - missing, many - missing - fails
            out[key, "find"] = named if case == "came" else rest if not share else laid if how == "laid" else five
            out[key, "named"] = named - (lost if how == "laid" else 0) if case == "came" else 0
        return [word for _, word in verdict(out, wanted)]
    assert sums() == ["yes", *["held"] * 6]
    assert sums(wanted=room_too) == ["yes", "held", "held"] * 2 + ["held"] * 4 and sums(wanted={key: many for key, many in room_too.items() if key[0] != "moved"}) == ["yes", *["held"] * 6]
    # As wide as the lamp's own cut ones are: written and read again it is the same picture, and its colours are in their places.
    assert [begins(gone(n, 5)) for n in range(4)] == [FROM] * 4, "the first count's pictures stay as they were"
    assert all(0 <= at <= most - part and 0 <= at + by <= most - part for n in range(4) for share in FAR for at, by, most, part in zip(begins(gone(n, share)), gone(n, share), (800, 600), PART))
    with tempfile.TemporaryDirectory() as folder:
        for wide in (313, 314, 315, 316):
            rows = [bytes(value for x in range(wide) for value in ((30, 30, 200) if x > 200 else (60, 160, 60))) for _ in range(20)]
            pictures._write_bmp(pathlib.Path(folder, "one.bmp"), rows)
            assert pictures._read_bmp(pathlib.Path(folder, "one.bmp"))[2] == rows, wide
    assert judged("moved", quiet.replace("thing: no", "thing: gone, a red box"))[2] is False
    assert sums(five=7) == ["no, and so 2 says nothing", *["no verdict"] * 2, *["held"] * 4]
    assert sums(laid=6)[1:3] == ["MISSED"] * 2 and sums(lost=3)[3:5] == ["MISSED"] * 2 and sums(named=22)[3:5] == ["MISSED"] * 2 and sums(fails=2)[5:] == ["MISSED"] * 2
    assert sums(missing=3)[0].startswith("answers are missing")
    # A lamp that dreams at each shifted pair and at no laid one, one that says no to everything, and one that is refused.
    with tempfile.TemporaryDirectory() as folder:
        files = {name: pathlib.Path(folder, name) for name in ("plain", "laid")}
        for name, path in files.items():
            path.write_text(name)
        asks = [(*key, n, [files["laid" if key[2] == "laid" else "plain"]] * 2) for key, many in wanted.items() for n in range(many)]
        said, ended = run(asks[:120], lambda prompt, older, newer: dream if base64.b64decode(older) == b"plain" else quiet)
        assert not ended and said[("moved", 2, "laid"), "find"] == 0 and said[("moved", 2, "as it is"), "find"] == said[("moved", 2, "as it is"), "of"] > 0

        def refused(*_):
            raise urllib.error.HTTPError("", 403, "", None, None)
        assert run(asks, refused)[1]
    farther()
    far = {("came", share, how): 26 for share in FAR[1:] for how in ("as it is", "laid")}
    far.update({("room", share, how): 40 for share in FAR for how in ("as it is", "laid") if share or how == "as it is"})
    assert sum(far.values()) == 436 and sums(wanted=far) == ["yes", *["held"] * 3, *["held"] * 3, "held", "held"] and sums(wanted=far, laid=6)[1:4] == ["MISSED"] * 3
    older, newer = room(0, 0, 120), room(30, 12, 140)
    assert lies(older, newer, (14, 6), OFF) == (30, 12), lies(older, newer, (14, 6), OFF)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--far", action="store_true")
    given.add_argument("--cases", default=",".join(TURNS))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.far:
        farther()
        given.cases = "came,room"
    chosen = given.cases.split(",")
    if set(chosen) - set(TURNS):
        sys.exit(f"no such case: {set(chosen) - set(TURNS)}")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="laid-"))
    folder.mkdir(parents=True, exist_ok=True)
    asks, off = all_pairs(folder, chosen)
    wanted = how_many(asks)
    for (case, share), by in sorted(off.items(), reverse=True):
        print(f"laid, {case} at {share} %: more than 3 points of 320 off in {sum(one > 3 for one in by)} of {len(by)}, {max(by):.0f} at the most")
    print(f"{len(asks)} calls", flush=True)
    if given.dry:
        return print(folder)
    # By turns, so that a slow minute falls on each alike.
    sums, ended = run(sorted(asks, key=lambda one: (one[3], one[0], one[1], one[2])), apart.asked)
    if ended:
        print("ended: refused, or three in a row")
    show(sums, wanted)


if __name__ == "__main__":
    main()
