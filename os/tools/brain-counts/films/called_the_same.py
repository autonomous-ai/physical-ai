#!/usr/bin/env python3
"""How many looks fall away if the lamp keeps every picture its model has called "the same", and does one of the moments get lost by it? No model: by the lamp's own measure of two pictures, over films whose moments are written down.

    called_the_same.py FOLDER SHEETS [FOLDER SHEETS ...] [--each] [--keep N ...]     as for `when_to_look.py`, whose pictures, measure and moments these are. Needs numpy and ffmpeg
    called_the_same.py --test

- **`today`:** behind its ten seconds a look is asked where one cell and more differ from *the one* picture asked of last; at once where fifty of a hundred do, two seconds behind the last (`Describer::show`, `is_known`, `is_much_else`).
- **`kept`:** the same, but a cell counts as another only where it looks as in *none* of the pictures the model has called the same since it last wrote the place down, that one with them; the newest N of them. "At once" goes by them too.
- **The model's answer** is taken from the sheet: "changed" where a moment has begun or ended since the picture last asked of, else "the same". `--errs P`: of the looks at nothing new P of 100 are called a change all the same, by lot. *Of 206 real looks in an hour among people 114 were "changed: no" (the PM, 8246635975).*

**A moment has a look** if the picture asked of lies between a second before its `from` and its `until`, or the film's end. **Lost:** `today` has a look at it and `kept` has none, from the same beginning. **Late:** `kept` has it more than a second behind `today`'s.
**Bars, set on 31 December, 13:50, before any run,** over the desk's films: at least a third fewer looks · at most 1 of 100 moments lost, no danger among them · at most 5 of 100 late by more than ten seconds.
What it leaves out: `when_to_look.py`'s own, and that films this short show little of an hour: whoever goes on working does the same movements again and again, so an hour should save more. Only recorded pictures of a lamp can say."""
import argparse, pathlib, random, sys  # noqa: E401

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from when_to_look import ANSWER, CELL, EVERY, FPS, HALF, HALF_SOONEST, HIGH, STEP, WIDE, group, lies_on, moments, pictures  # noqa: E402


def others(mine, other):
    """`differs` of `when_to_look.py`, but which cells and not how many."""
    if mine is other or not np.abs(mine - other).any():
        return np.zeros((HIGH // CELL, WIDE // CELL), bool)
    right, down = lies_on(mine, other)
    ry, rx = abs(down) + 1, abs(right) + 1
    window, sums = (slice(ry, HIGH - ry), slice(rx, WIDE - rx)), []
    by = np.zeros((HIGH, WIDE), np.int64)
    there = np.zeros((HIGH, WIDE), np.int64)
    there[window] = 1
    points = there.reshape(HIGH // CELL, CELL, WIDE // CELL, CELL).sum((1, 3)) * STEP
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            r, d = right + x, down + y
            by[window] = mine[window] - other[ry + d:HIGH - ry + d, rx + r:WIDE - rx + r]
            sums.append(by.reshape(HIGH // CELL, CELL, WIDE // CELL, CELL).sum((1, 3)))
    return (points > 0) & ((np.min(sums, 0) >= points) | (np.max(sums, 0) <= -points))


def share(cells):
    return int(-(-int(cells.sum()) * 100 // cells.size))


def looks(count, start, cells, changes, most, errs=0, seed=0):
    """[(second asked, called a change)] of `count` pictures of a film that began `start` seconds behind a look. `cells(a, b)`: which differ; `changes`: the seconds at which something came, went or ended; `most`: how many it keeps, 1 is today's."""
    out, kept, began, last, lot = [], [0], -start, 0.0, random.Random(seed)
    for k in range(count):
        now = k / FPS
        if now - began < max(HALF_SOONEST, ANSWER):
            continue
        apart = cells(k, kept[-1])
        for one in kept[-2::-1]:
            if not apart.any():
                break
            apart = apart & cells(k, one)
        if not apart.any() or now - began < EVERY and share(apart) < HALF:
            continue
        new = any(last < at <= now for at in changes) or lot.random() * 100 < errs
        out.append((now, new))
        kept = [k] if new or most == 1 else (kept + [k])[-most:]
        began, last = now, now
    return out


def one_film(film, sheet, keeps, errs):
    frames, seen = list(pictures(film)), {}

    def cells(a, b):
        if (a, b) not in seen:
            seen[a, b] = others(frames[a], frames[b])
        return seen[a, b]
    end, its = len(frames) / FPS, moments(sheet)
    changes = sorted({at for since, until, *_ in its for at in (since, until) if 0 < at < end})
    rows = {}
    for most in keeps:
        runs = [looks(len(frames), start, cells, changes, most, errs, start) for start in range(10)]
        hits = [(kind, act, since, start, next((now for now, _ in run if since - 1 <= now <= min(until, end)), None)) for since, until, kind, act in its for start, run in enumerate(runs)]
        rows[most] = (sum(map(len, runs)) / 10, sum(new for run in runs for _, new in run) / 10, hits)
    return pathlib.Path(film).stem, end, rows


def show(folder, done, keeps, each):
    minutes = sum(end for _, end, _ in done) / 60
    print(f"\n**{folder}: {len(done)} films, {minutes:.1f} minutes, each from ten beginnings**\n\n| keeps | looks a minute | against today | of them \"the same\" | a danger | comes or goes | a thing | lost | late by 1 s, by 10 s | won |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    base = None
    for most in keeps:
        cost, new = (sum(rows[most][n] for _, _, rows in done) for n in (0, 1))
        base = base or cost
        got = []
        for name in ("a danger, yes", "comes or goes", "a thing"):
            its = [hit[4] for _, _, rows in done for hit in rows[most][2] if group(*hit[:2]) == name]
            got.append(f"{sum(at is not None for at in its)} of {len(its)}")
        pairs = [(film, a, b) for film, _, rows in done for a, b in zip(rows[keeps[0]][2], rows[most][2]) if group(*a[:2])]
        lost, won = [(f, a) for f, a, b in pairs if a[4] is not None and b[4] is None], sum(a[4] is None and b[4] is not None for _, a, b in pairs)
        late = [b[4] - a[4] for _, a, b in pairs if None not in (a[4], b[4])]
        print(f"| {'today, 1' if most == 1 else most} | {cost / minutes:.1f} | {cost / base:.2f} | {100 * (cost - new) / max(cost, 0.1):.0f} % | " + " | ".join(got) + f" | {len(lost)} of {len(pairs)} | {sum(x > 1 for x in late)}, {sum(x > 10 for x in late)} | {won} |")
        if each and lost:
            print("   lost: " + ", ".join(sorted({f"{f} {a[0]} at {a[2]:g}" for f, a in lost})))


def test():
    flat = np.full((HIGH, WIDE), 100, np.int32)
    keys, mouse, cup, both = (flat.copy() for _ in range(4))
    keys[60:80, 40:80] = 180
    mouse[60:80, 110:140] = 180
    cup[20:30, 20:30] = 30
    both[60:80, 40:80] = 180
    both[20:30, 20:30] = 30
    # A hand goes between the keys and the mouse each eleven seconds; at 100 s a cup is put down.
    film = [(mouse if k // (11 * FPS) % 2 else keys) if k / FPS < 100 else both for k in range(130 * FPS)]
    cells = lambda a, b: others(film[a], film[b])  # noqa: E731
    today, kept = (looks(len(film), 0, cells, [100], n) for n in (1, 8))
    assert len(today) >= 9 and [new for _, new in kept] == [False, True] and 11 <= kept[0][0] < 12 and 100 <= kept[1][0] < 101, (today, kept)
    # A thing that was there and goes is another one: what lay under it has been seen in no picture.
    gone = [both if k / FPS < 50 else keys for k in range(80 * FPS)]
    assert looks(len(gone), 0, lambda a, b: others(gone[a], gone[b]), [50], 8) == [(50.0, True)]
    from when_to_look import differs
    lot = np.random.default_rng(3)
    for _ in range(20):
        a = lot.integers(0, 255, (HIGH // 10, WIDE // 10)).repeat(10, 0).repeat(10, 1).astype(np.int32)
        b = np.where(lot.random((HIGH // 10, WIDE // 10)).repeat(10, 0).repeat(10, 1) < .2, a[::-1], np.roll(a, 2, 1)).astype(np.int32)
        assert share(others(a, b)) == differs(a, b)
    print("test: green")


def main():
    from concurrent.futures import ProcessPoolExecutor
    given = argparse.ArgumentParser()
    given.add_argument("pairs", nargs="*")
    given.add_argument("--each", action="store_true")
    given.add_argument("--errs", type=float, default=0)
    given.add_argument("--keep", type=int, nargs="+", default=[2, 4, 8, 32])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.pairs or len(given.pairs) % 2:
        sys.exit(__doc__)
    keeps = [1] + [n for n in given.keep if n != 1]
    for folder, sheets in zip(given.pairs[::2], given.pairs[1::2]):
        its = [(film, sheet) for film in sorted(pathlib.Path(folder).glob("*.mp4")) if (sheet := pathlib.Path(sheets, film.stem + ".csv")).exists()]
        with ProcessPoolExecutor(8) as pool:
            done = list(pool.map(one_film, *zip(*its), [keeps] * len(its), [given.errs] * len(its)))
        show(pathlib.Path(sheets).name, done, keeps, given.each)


if __name__ == "__main__":
    main()
