#!/usr/bin/env python3
"""Once the head has turned a little, is the thing still where it was? By the joints and by what lies about it, and nobody asked. (L on #13392, 1 January: "where a thing is", 91 questions an hour.) No model, no lamp.

    python3 -B thing_kept.py            forty-five free recordings, two stills of each 22 s apart; they are fetched and held against their sums
    python3 -B thing_kept.py --many     all of them, with one, two, four, eight and sixteen older pictures from other turns of the head: how many of the newest does any of them settle?
    python3 -B thing_kept.py --stays    all of them, with the head where it stood: how often is nothing different about the thing, and how often nothing at all?
    python3 -B thing_kept.py --test

Today the place of an answer holds only as long as the lamp stands as it stood (`find::LookedFor`): with each turn of the head the question goes out again. Here `another::Grey::still_at` begins at the
place the joints say, and the rest is as it is today: what lies about the thing is laid on each other, by less than a cell aside of that, and nothing there may differ. `kept` is that function, in numpy.

Each picture is a cut of four fifths of a still. The newer one is taken from elsewhere, as if the head had turned: up to a quarter of a picture aside, up to 3 of 100 nearer or farther, up to 2 degrees rolled.
The joints are off by some 1 of 100 (1.5 points of 160; on the lamp 0.2 to 0.5 of 100, `room_memory.py`). The things are those of `all_at_once.py`, a mug, a box and a screen, drawn into the stills.

| case | right |
|---|---|
| stands: it is in both, 22 s apart, and whoever sits there has moved | its place, within 4 of 100 of the picture |
| gone: it is in the older one alone | "ask" |
| elsewhere: the newer picture is of another room | "ask" |

**Bars, before the first run:** stands: a wrong place in at most 1 of 100, and at least half of them without a question · gone: taken for still there in at most 2 of 100 · elsewhere: in none.
**The first way missed all but the last, 1 January:** without the joints, the whole picture laid by its waves as the room's memory does, whoever sits there drew it after them as they moved: 3 wrong places and 64
asked of 91, 2 gone ones taken for still there. *Two faults of mine were in that run, a screen's place and things at the very edge; with both mended it was no better, 26 of 72 kept and 3 wrong.*
**The second, by the joints, found the place, 533 of 810 and 2 wrong, but took 47 gone ones of 810 and 25 of another room for still there:** a light mug before a light wall changes no cell by enough.
**The third, this one, asks besides that the outlines about it are the same,** `OUTLINE` in a window of 21 points. The two numbers were chosen on the recordings with an even number, out of twelve pairs that
differed little; the bars are held against the others alone, which nobody had looked at for it.
**With the head where it stood** (`--stays`, 1 January) the lamp went by the light alone (`Grey::still_at`) until 2 January, and 10 gone ones of 810 were still there for it. Since then the outline has to be the same here too: may its picture stay, whoever sits there by now? "Nothing at all is different" is the
other way, `Grey::differs`, and with somebody in the picture it's hardly ever so. No bars, it says which of the two to take.
**What it can't show:** our lens, whose picture is bent at the rim, an arm that lifts, and a bright thing on something as bright."""
import concurrent.futures, pathlib, random, sys, tempfile  # noqa: E401

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "thing-or-somebody"))

HIGH, WIDE, CELL, STEP, TURNS, OFF, JOINTS, AROUND, OUTLINE, FLAT = 120, 160, 10, 8, 6, .04, 1.5, 10, .8, 60.
# A quarter of the still higher than they are drawn there, and further in: at the edge of a picture nothing can be held against anything.
UP, IN = 150, {"cup": 480, "box": 140, "screen": 140}
PLACES = {"cup": (.72, .665), "box": (.287, .61), "screen": (.3, .583)}


def about(at, most):
    """The cells about it, from where to where."""
    first = min(int(at * most), most - 1) // CELL * CELL
    return max(0, first - CELL), min(most, first + 2 * CELL)


def is_other(now, was, right, down, top, left):
    """As `Grey::is_other_in`: the cell is brighter, or darker, by more than the step however the two lie within a point."""
    inner = lambda at, most, by: (max(at, abs(by) + 1), min(at + CELL, most - abs(by) - 1))  # noqa: E731
    (x, xx), (y, yy) = inner(left, WIDE, right), inner(top, HIGH, down)
    if xx <= x or yy <= y:
        return False
    by = [(now[y:yy, x:xx] - was[y + b:yy + b, x + a:xx + a]).mean() for a in (right - 1, right, right + 1) for b in (down - 1, down, down + 1)]
    return min(by) >= STEP or max(by) <= -STEP


def same_outline(was, now, way, at):
    """Structure and contrast in one window about `at` in the newer one, never light: 1 the same, 0 nothing. However the two lie within a point. None where too little of both is there to say."""
    (right, down), column, row = way, round(at[0] * WIDE), round(at[1] * HIGH)
    y, yy = max(1, row - AROUND, 1 - down), min(HIGH - 1, row + AROUND + 1, HIGH - 1 - down)
    x, xx = max(1, column - AROUND, 1 - right), min(WIDE - 1, column + AROUND + 1, WIDE - 1 - right)
    if yy - y <= AROUND or xx - x <= AROUND:
        return None
    here, like = now[y:yy, x:xx], []
    for a in (right - 1, right, right + 1):
        for b in (down - 1, down, down + 1):
            there = was[y + b:yy + b, x + a:xx + a]
            both = ((here - here.mean()) * (there - there.mean())).mean()
            like.append((2 * both + FLAT) / (here.var() + there.var() + FLAT))
    return max(like)


def kept(was, now, at, turned):
    """Where what stands `at` in `was` stands in `now`, each a part of the picture, by the joints `turned` so far to the right and down since; or None: ask."""
    was, now = was.astype(int), now.astype(int)
    if not all(0 <= a + by < 1 for a, by in zip(at, turned)):
        return None
    guess = round(-turned[0] * WIDE), round(-turned[1] * HIGH)
    (left, right), (top, low) = about(at[0] + turned[0], WIDE), about(at[1] + turned[1], HIGH)
    # Only what both show, however they lie.
    x = max(left, max(0, -guess[0]) + CELL), min(right, WIDE - max(0, guess[0]) - CELL)
    y = max(top, max(0, -guess[1]) + CELL), min(low, HIGH - max(0, guess[1]) - CELL)
    if x[1] - x[0] < CELL or y[1] - y[0] < CELL:
        return None
    less = CELL - 1

    def apart(way):
        a, b = way
        return abs(now[y[0]:y[1], x[0]:x[1]] - was[y[0] + b:y[1] + b, x[0] + a:x[1] + a]).sum(), abs(a - guess[0]) + abs(b - guess[1])
    way = min(((guess[0] + a, guess[1] + b) for a in range(-less, less + 1) for b in range(-less, less + 1)), key=apart)
    if any(is_other(now, was, *way, t, side) for t in range(top, low, CELL) for side in range(left, right, CELL)):
        return None
    place = at[0] - way[0] / WIDE, at[1] - way[1] / HIGH
    return place if all(0 <= part <= 1 for part in place) and (same_outline(was, now, way, place) or 0) >= OUTLINE else None


def seen(still, turn):
    """What the lamp has of a still of 200 by 150: a cut of 160 by 120 from `turn`, and where a part of the still is in it."""
    left, top, near, roll = turn
    across, along = (np.arange(WIDE) - WIDE / 2) * near, (np.arange(HIGH) - HIGH / 2) * near
    xs = left + WIDE / 2 + across[None] * np.cos(roll) - along[:, None] * np.sin(roll)
    ys = top + HIGH / 2 + across[None] * np.sin(roll) + along[:, None] * np.cos(roll)
    xs, ys = np.clip(xs, 0, still.shape[1] - 1.001), np.clip(ys, 0, still.shape[0] - 1.001)
    x, y = xs.astype(int), ys.astype(int)
    right, down = xs - x, ys - y
    line = lambda y: still[y, x] * (1 - right) + still[y, x + 1] * right  # noqa: E731
    grey = (line(y) * (1 - down) + line(y + 1) * down).astype(np.uint8)

    def place(at):
        dx, dy = at[0] * still.shape[1] - left - WIDE / 2, at[1] * still.shape[0] - top - HIGH / 2
        return ((dx * np.cos(roll) + dy * np.sin(roll)) / near + WIDE / 2) / WIDE, ((dy * np.cos(roll) - dx * np.sin(roll)) / near + HIGH / 2) / HIGH
    return grey, place


def turns(chance):
    return chance.uniform(0, 40), chance.uniform(0, 30), chance.uniform(.97, 1.03), np.radians(chance.uniform(-2, 2))


def small(rows):
    """A still of 800 by 600 as 200 by 150 in grey, each the mean of sixteen."""
    points = np.frombuffer(b"".join(bytes(row) for row in rows), np.uint8).reshape(len(rows), -1, 3) @ np.array([.114, .587, .299])
    return points[:600, :800].reshape(150, 4, 200, 4).mean((1, 3))


def stills(job):
    """{thing: (the older one with it, the newer one with it, the newer one without)}"""
    import all_at_once as whole
    import apart
    import in_fields
    number, one, folder = job
    own = folder / f"room-{number}"
    own.mkdir(exist_ok=True)
    first, second = in_fields.still(one, 0, own), in_fields.still(one, 1, own)
    shapes = {"cup": whole.CUP_DRAWN, "box": apart.BOX_DRAWN, "screen": apart.LIT}
    put = lambda rows, name: small(apart.drawn(rows[:-UP], in_fields.beside(shapes[name], IN[name])) + rows[-UP:])  # noqa: E731
    bare = small(second)
    return {name: (put(first, name), put(second, name), bare) for name in shapes}


def count(rooms, kept=kept):
    chance, got = random.Random(1), {"stands": [], "gone": [], "elsewhere": []}
    for number, room in enumerate(rooms):
        other = rooms[(number + 1) % len(rooms)]
        for name, (older, newer, bare) in room.items():
            for _ in range(TURNS):
                was, here = seen(older, turns(chance))
                then = turns(chance)
                now, there = seen(newer, then)
                at, right = here(PLACES[name]), there(PLACES[name])
                if not all(.03 < part < .97 for part in (*at, *right)):
                    continue
                turned = [b - a + chance.gauss(0, JOINTS) / most for a, b, most in zip(at, right, (WIDE, HIGH))]
                found = kept(was, now, at, turned)
                off = found and max(abs(a - b) for a, b in zip(found, right))
                got["stands"].append("ask" if found is None else "wrong" if off > OFF else "right")
                got["gone"].append("ask" if kept(was, seen(bare, then)[0], at, turned) is None else "wrong")
                got["elsewhere"].append("ask" if kept(was, seen(other[name][2], then)[0], at, turned) is None else "wrong")
    return got


def several(rooms):
    """With more than one older picture: whether the first that says anything says it right, and whether any takes a gone one for still there. No bars, it says how many to keep."""
    chance, got = random.Random(5), {}
    for room in rooms:
        for name, (older, newer, bare) in room.items():
            for _ in range(5):
                then = turns(chance)
                now, there = seen(newer, then)
                right, gone = there(PLACES[name]), seen(bare, then)[0]
                if not all(.03 < part < .97 for part in right):
                    continue
                found, is_taken = None, False
                for many in range(1, 17):
                    was, here = seen(older, turns(chance))
                    at = here(PLACES[name])
                    if all(.03 < part < .97 for part in at):
                        turned = [b - a + chance.gauss(0, JOINTS) / most for a, b, most in zip(at, right, (WIDE, HIGH))]
                        found = found or kept(was, now, at, turned)
                        is_taken |= kept(was, gone, at, turned) is not None
                    of = got.setdefault(many, [0, 0, 0, 0])
                    wrong = bool(found) and max(abs(a - b) for a, b in zip(found, right)) > OFF
                    for place, so in enumerate((True, bool(found), wrong, is_taken)):
                        of[place] += so
    print("| older pictures | of | settled | in a wrong place | gone, taken for still there |\n|---:|---:|---:|---:|---:|")
    for many in (1, 2, 4, 8, 16):
        print(f"| {many} | " + " | ".join(map(str, got[many])) + " |")
    return got


def still_at(was, now, at):
    """As `Grey::still_at`: the same from one stand, in light and in outline; at the very edge, where no outline can be held, by the light alone."""
    was, now = was.astype(int), now.astype(int)
    (left, right), (top, low) = about(at[0], WIDE), about(at[1], HIGH)
    is_same = lambda way: not any(is_other(now, was, *way, t, side) for t in range(top, low, CELL) for side in range(left, right, CELL))  # noqa: E731
    def is_alike(way, place):
        alike = same_outline(was, now, way, place)
        return alike is None or alike >= OUTLINE
    if is_same((0, 0)):
        return at if is_alike((0, 0), at) else None
    x, y, less = (max(left, CELL), min(right, WIDE - CELL)), (max(top, CELL), min(low, HIGH - CELL)), CELL - 1
    apart = lambda way: (abs(now[y[0]:y[1], x[0]:x[1]] - was[y[0] + way[1]:y[1] + way[1], x[0] + way[0]:x[1] + way[0]]).sum(), abs(way[0]) + abs(way[1]))  # noqa: E731
    way = min(((a, b) for a in range(-less, less + 1) for b in range(-less, less + 1)), key=apart)
    place = at[0] - way[0] / WIDE, at[1] - way[1] / HIGH
    return place if is_same(way) and all(0 <= part <= 1 for part in place) and is_alike(way, place) else None


def nothing_differs(was, now):
    """As `Grey::differs` being 0: laid on each other whole, step by step, no cell is another."""
    was, now = was.astype(int), now.astype(int)
    apart = lambda way: abs(now[CELL:HIGH - CELL, CELL:WIDE - CELL] - was[CELL + way[1]:HIGH - CELL + way[1], CELL + way[0]:WIDE - CELL + way[0]]).sum()  # noqa: E731
    way = (0, 0)
    while True:
        beside = [(way[0] + a, way[1] + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)) if max(abs(way[0] + a), abs(way[1] + b)) < CELL]
        best = min(beside, key=apart)
        if apart(best) >= apart(way):
            return not any(is_other(now, was, *way, top, side) for top in range(0, HIGH, CELL) for side in range(0, WIDE, CELL))
        way = best


def stays(rooms):
    chance, got = random.Random(7), {"about the thing": [0] * 5, "anywhere": [0] * 5}
    for number, room in enumerate(rooms):
        for name, (older, newer, bare) in room.items():
            for _ in range(TURNS):
                turn = turns(chance)
                (was, here), elsewhere = seen(older, turn), rooms[(number + 1) % len(rooms)][name][2]
                at = here(PLACES[name])
                if not all(.03 < part < .97 for part in at):
                    continue
                now, gone, other = (seen(still, turn)[0] for still in (newer, bare, elsewhere))
                for how, holds in (("about the thing", lambda one: still_at(was, one, at)), ("anywhere", lambda one: at if nothing_differs(was, one) else None)):
                    found = holds(now)
                    wrong = found is not None and max(abs(a - b) for a, b in zip(found, at)) > OFF
                    for place, so in enumerate((True, found is not None, wrong, holds(gone) is not None, holds(other) is not None)):
                        got[how][place] += so
    print("| nothing is different | of | so, and nobody is asked | in a wrong place | gone, taken for still there | another room, taken for this one |\n|---|---:|---:|---:|---:|---:|")
    for how, numbers in got.items():
        print(f"| {how} | " + " | ".join(map(str, numbers)) + " |")
    return got


def verdict(got):
    print("| case | of | its place | a wrong one, or taken for still there | asked |\n|---|---:|---:|---:|---:|")
    share = {}
    for case, all_of in got.items():
        n = {how: all_of.count(how) for how in ("right", "wrong", "ask")}
        share[case] = {how: many / max(1, len(all_of)) for how, many in n.items()}
        print(f"| {case} | {len(all_of)} | {n['right']} | {n['wrong']} | {n['ask']} |")
    missed = [what for what, is_so in (("a wrong place", share["stands"]["wrong"] > .01), ("fewer than half without a question", share["stands"]["right"] < .5), ("gone, and taken for still there", share["gone"]["wrong"] > .02), ("another room", share["elsewhere"]["wrong"] > 0)) if is_so]
    print("\n" + ("MISSED: " + "; ".join(missed) if missed else "HELD"))
    return missed


def test():
    chance = np.random.default_rng(3)
    coarse = chance.uniform(20, 230, (20, 26))
    y, x = np.mgrid[0:150, 0:200] / 8
    (row, column), (down, right) = (y.astype(int), x.astype(int)), (y % 1, x % 1)
    line = lambda row: coarse[row, column] * (1 - right) + coarse[row, column + 1] * right  # noqa: E731
    room = line(row) * (1 - down) + line(row + 1) * down
    cup, at = room.copy(), (.55, .55)
    cup[72:92, 102:110], cup[72:92, 110:118] = 20, 235
    was, here = seen(cup, (10, 10, 1, 0))
    now, there = seen(cup, (35, 18, 1, 0))
    turned = [b - a + .01 for a, b in zip(here(at), there(at))]
    found = kept(was, now, here(at), turned)
    assert max(abs(a - b) for a, b in zip(found, there(at))) < .01, found
    assert kept(was, now, here(at), (0, 0)) is None, "without the joints it is another place"
    assert kept(was, seen(room, (35, 18, 1, 0))[0], here(at), turned) is None, "the cup is gone"
    rooms = [{"cup": (cup, cup, room), "box": (cup, cup, room)}] * 2
    assert "a wrong place" in verdict(count(rooms, lambda *of: (0, 0))) and verdict(count(rooms, lambda *of: None)) == ["fewer than half without a question"]
    # Here the cup stands elsewhere than the count's things do, so none is ever gone.
    (of, one, *_), (_, four, wrong, _) = (several(rooms)[many] for many in (1, 4))
    assert of / 2 < one <= four and wrong == 0
    # Somebody moves at the other side: nothing is different about the cup, and something is somewhere. Gone, it's seen by both.
    cup = room.copy()
    cup[90:110, 136:144], cup[90:110, 144:152] = 20, 235
    moved = cup.copy()
    moved[30:60, 20:50] = 250 - moved[30:60, 20:50]
    about_it, anywhere = stays([{"cup": (cup, moved, room)}] * 2).values()
    assert about_it[0] == about_it[1] > 0 and anywhere[1] == about_it[2] == about_it[3] == anywhere[3] == 0, (about_it, anywhere)
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    import json
    every = json.loads((HERE.parents[1] / "thing-or-somebody/all.json").read_text(encoding="utf-8"))["stills"]
    with tempfile.TemporaryDirectory() as made, concurrent.futures.ProcessPoolExecutor(4) as many:
        every_one = "--many" in sys.argv or "--stays" in sys.argv
        rooms = list(many.map(stills, [(n, one, pathlib.Path(made)) for n, one in enumerate(every) if n % 2 or every_one]))
        stays(rooms) if "--stays" in sys.argv else several(rooms) if every_one else verdict(count(rooms))


if __name__ == "__main__":
    main()
