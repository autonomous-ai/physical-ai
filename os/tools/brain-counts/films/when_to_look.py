#!/usr/bin/env python3
"""When should the lamp look closer? Six ways, side by side over films whose moments are written down, by the lamp's own measure of how much two pictures differ. No model.

    when_to_look.py FOLDER SHEETS [FOLDER SHEETS ...] [--each]     FOLDER: `NAME.mp4`; SHEETS: `NAME.csv` (from,until,kind,words,act,what). Needs numpy and ffmpeg
    when_to_look.py --test

- **`today`:** a look ten seconds behind the last at the earliest, as soon as a cell and more differ from the picture that was last asked of: after a long rest at once, then not for ten seconds (`Describer::show`, `is_known`, on `d0a208146f`).
- **`much`** (the PM, 8240431584): the same, and at once where ten cells of a hundred and more differ, three seconds behind the last look at the earliest.
- **`most`** (Brain Loop, 8240390945): every ten seconds, but asked of the picture since the last look that differs most from it, and not of the newest.
- **`both`:** `much`, and at its ten seconds as `most`.
- **`once`:** `much`, but never two at once in a row: behind such a look the next waits its ten seconds. *Added at 8:26, after the first four had been counted over all these films: a proposal, and no test of it.*
- **`half`** (Radio, 8240712604; the PM's choice at 8:39): at once where fifty cells differ, `MUCH` of `another.rs`, two seconds behind the last look at the earliest. *The bar for it, the PM's: a look for four in five of the dangers.*

How much two pictures differ is `Grey::differs` of `another.rs`, number by number: 160 by 120 points, laid on each other first, 8 of 255 in a cell of ten by ten. The film is cut to 16:9 as the test lamp's stand-in for its camera does it.
**What it leaves out:** the head stands still · a look has its answer in 1.2 s, and the next may begin then · the look at somebody who turns to the lamp, which comes at once in all of them · whether our Qwen says the right thing of the picture it gets.

Each film from ten starting moments, a second apart, its first picture standing there before as on the lamp. **A moment has a look** if the picture asked of lies between a second before its `from` and its `until`, once with the film's end as the end, once with its last picture standing for ten seconds more, as a fire doesn't end with a film.
**Bars, set on 31 December, 8:23, before any run:** a look for 9 of 10 of the dangers with `yes`, and at most half as many looks again as `today` over Moves' films of people at a table."""
import argparse, collections, csv, json, pathlib, statistics, subprocess, sys, tempfile  # noqa: E401

import numpy as np

WIDE, HIGH, CELL, STEP = 160, 120, 10, 8
FPS, EVERY, SOONEST, MUCH, ANSWER = 3, 10.0, 3.0, 10, 1.2
HALF, HALF_SOONEST = 50, 2.0
WAYS = ("today", "much", "most", "both", "once", "half")
LESS = CELL - 1


def pictures(film):
    shape = f"fps={FPS},scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,scale={WIDE}:{HIGH}:flags=area,format=gray"
    out = subprocess.run(["ffmpeg", "-v", "error", "-i", str(film), "-vf", shape, "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(out, np.uint8).reshape(-1, HIGH, WIDE).astype(np.int32)


def lies_on(mine, other):
    """How far the other is shifted where the two fit best, from no shift on a point at a time, by less than a cell."""
    inner = mine[CELL:HIGH - CELL, CELL:WIDE - CELL]

    def apart(shift):
        right, down = shift
        return int(np.abs(inner - other[CELL + down:HIGH - CELL + down, CELL + right:WIDE - CELL + right]).sum())
    at, best = (0, 0), apart((0, 0))
    while best:
        near = [(at[0] + x, at[1] + y) for x, y in ((-1, 0), (1, 0), (0, -1), (0, 1)) if abs(at[0] + x) <= LESS and abs(at[1] + y) <= LESS]
        least, to = min((apart(one), one) for one in near)
        if least >= best:
            break
        best, at = least, to
    return at


def differs(mine, other):
    """How many of 100 cells show something else; any at all is 1 at least."""
    if mine is other or not np.abs(mine - other).any():
        return 0
    right, down = lies_on(mine, other)
    least, most, points = None, None, None
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            r, d = right + x, down + y
            rx, ry = abs(right) + 1, abs(down) + 1
            by = np.zeros((HIGH, WIDE), np.int64)
            window = (slice(ry, HIGH - ry), slice(rx, WIDE - rx))
            by[window] = mine[window] - other[ry + d:HIGH - ry + d, rx + r:WIDE - rx + r]
            cells = by.reshape(HIGH // CELL, CELL, WIDE // CELL, CELL).sum((1, 3))
            if least is None:
                there = np.zeros((HIGH, WIDE), np.int64)
                there[window] = 1
                points = there.reshape(HIGH // CELL, CELL, WIDE // CELL, CELL).sum((1, 3)) * STEP
                least, most = cells, cells
            else:
                least, most = np.minimum(least, cells), np.maximum(most, cells)
    others = int(((points > 0) & ((least >= points) | (most <= -points))).sum())
    return -(-others * 100 // points.size)


def looks(frames, way, start, known, stands=0):
    """[(second asked, second of the picture asked of)] of one film that began `start` seconds behind a look. `known(a, b)`: how much two of its pictures differ."""
    out, answered, began, best, soon = [(-start, 0)], 0, -start, (0, None), False
    n = len(frames) + int(stands * FPS)
    for k in range(n):
        now, at = k / FPS, min(k, len(frames) - 1)
        apart = known(at, answered)
        if way in ("most", "both") and apart > best[0]:
            best = (apart, k)
        if now - began < ANSWER:
            continue
        due = now - began >= EVERY
        much = apart >= HALF and now - began >= HALF_SOONEST if way == "half" else way in ("much", "both", "once") and now - began >= SOONEST and apart >= MUCH and not (way == "once" and soon)
        if not (due or much):
            continue
        of = k
        if way in ("most", "both") and not much and best[1] is not None:
            of = best[1]
        elif apart == 0:
            continue
        out.append((now, of / FPS))
        soon = not due
        answered, began, best = min(of, len(frames) - 1), now, (0, None)
    return out


def moments(name):
    with open(name, newline="", encoding="utf-8-sig") as file:
        return [(float(row["from"]), float(row["until"]) if row["until"].strip() else float("inf"), row["kind"].strip(), row["act"].strip()) for row in csv.DictReader(file)]


def one_film(film, sheet, stands):
    frames = list(pictures(film))
    seen = {}

    def known(a, b):
        if (a, b) not in seen:
            seen[a, b] = differs(frames[a], frames[b])
        return seen[a, b]
    long, its = len(frames) / FPS, moments(sheet)
    rows = []
    for way in WAYS:
        asked = [looks(frames, way, start, known, stands) for start in range(10)]
        hits = []
        for since, until, kind, act in its:
            for run in asked:
                there = [now for now, of in run[1:] if since - 1 <= of <= min(until, long + stands)]
                hits.append((kind, act, since, there[0] - since if there else None))
        old = [now - of for run in asked for now, of in run[1:]]
        rows.append((way, hits, sum(len(run) - 1 for run in asked) / 10, old))
    return pathlib.Path(film).stem, long, rows


def group(kind, act):
    return "a danger, yes" if (kind, act) == ("danger", "yes") else "comes or goes" if kind in ("came", "left") else "a thing" if kind in ("new", "gone", "moved", "changed") else None


def show(folder, done, each, stands):
    minutes = sum(long + stands for _, long, _ in done) / 60
    print(f"\n**{folder}: {len(done)} films, {minutes:.1f} minutes, the last picture stands {stands:g} s**\n\n| way | looks a minute | against `today` | " + " | ".join(names := ("a danger, yes", "comes or goes", "a thing")) + " | asked of a picture over 3 s old |\n|---|---:|---:|" + "---:|" * 4)
    base = None
    for n, way in enumerate(WAYS):
        cost = sum(rows[n][2] for _, _, rows in done)
        base = base or cost
        cells = []
        for name in names:
            its = [late for _, _, rows in done for kind, act, _, late in rows[n][1] if group(kind, act) == name]
            got = [late for late in its if late is not None]
            cells.append(f"{len(got)} of {len(its)} ({100 * len(got) / len(its):.0f} %), {max(0, statistics.median(got)):.1f} s" if got else f"0 of {len(its)}")
        old = [age for _, _, rows in done for age in rows[n][3]]
        print(f"| `{way}` | {cost / minutes:.1f} | {cost / base:.2f} | " + " | ".join(cells) + f" | {sum(age > 3 for age in old)} of {len(old)} |")
    if each:
        print("\n| film | danger from | " + " | ".join(f"`{way}`" for way in WAYS) + " |\n|---|---:|" + "---:|" * len(WAYS))
        for film, _, rows in done:
            for since in sorted({hit[2] for hit in rows[0][1] if hit[:2] == ("danger", "yes")}):
                its = [[late for kind, act, at, late in hits if (kind, act, at) == ("danger", "yes", since)] for _, hits, _, _ in rows]
                print(f"| {film} | {since:g} | " + " | ".join(f"{sum(late is not None for late in one)} of {len(one)}" for one in its) + " |")


def test():
    flat = np.full((HIGH, WIDE), 100, np.int32)
    lit = flat.copy()
    lit[40:60, 40:80] += 50
    assert differs(flat, flat) == 0 and differs(flat, flat + 7) == 0 and differs(flat, flat + 9) == 100, differs(flat, flat + 9)
    assert 4 <= differs(lit, flat) <= 5, differs(lit, flat)
    # The same picture, laid three points to the side, shows nothing else.
    rough = np.random.default_rng(1).integers(0, 255, (HIGH // 4, WIDE // 4)).repeat(4, 0).repeat(4, 1).astype(np.int32)
    assert differs(rough, np.roll(rough, 3, 1)) <= 1, differs(rough, np.roll(rough, 3, 1))
    burns = flat.copy()
    burns[20:80, 40:120] += 100
    # Somebody puts a cup down at second 11, which is looked at. It burns from 14 to 17, and is over before the next look of today's.
    cup = flat.copy()
    cup[100:112, 20:32] += 90
    film = [flat if k / FPS < 11 else np.maximum(burns, cup) if 14 <= k / FPS < 17 else cup for k in range(90)]
    known = lambda a, b: differs(film[a], film[b])  # noqa: E731
    got = {way: [[round(now, 1), round(of, 1)] for now, of in looks(film, way, 0, known)[1:]] for way in WAYS}
    assert got["today"] == [[11.0, 11.0]], got
    assert got["much"] == [[11.0, 11.0], [14.0, 14.0], [17.0, 17.0]] and got["both"][1] == [14.0, 14.0], got
    assert got["half"] == got["today"], got
    # Half of the picture is another one.
    wide = flat.copy()
    wide[:, :100] = 250
    room = [flat if k / FPS < 11 else wide if 13 <= k / FPS < 17 else cup for k in range(90)]
    its = [round(at, 1) for at, _ in looks(room, "half", 0, lambda a, b: differs(room[a], room[b]))[1:]]
    assert its == [11.0, 13.0, 17.0], its
    assert got["once"] == [[11.0, 11.0], [14.0, 14.0], [24.0, 24.0]], got
    # Seen at 21 what was there at 14; and that it's over, ten seconds later.
    assert got["most"] == [[11.0, 11.0], [21.0, 14.0], [31.0, 17.0]][:len(got["most"])] and len(got["most"]) >= 2, got
    nothing = [flat] * 90
    assert all(looks(nothing, way, 3, lambda a, b: 0) == [(-3, 0)] for way in WAYS)
    print(json.dumps(got))
    print("test: green")


def main():
    from concurrent.futures import ProcessPoolExecutor
    given = argparse.ArgumentParser()
    given.add_argument("pairs", nargs="*")
    given.add_argument("--each", action="store_true")
    given.add_argument("--stands", type=float, nargs="+", default=[0, 10])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.pairs or len(given.pairs) % 2:
        sys.exit(__doc__)
    for folder, sheets in zip(given.pairs[::2], given.pairs[1::2]):
        its = [(film, sheet) for film in sorted(pathlib.Path(folder).glob("*.mp4")) if (sheet := pathlib.Path(sheets, film.stem + ".csv")).exists()]
        for stands in given.stands:
            with ProcessPoolExecutor(6) as pool:
                done = list(pool.map(one_film, *zip(*its), [stands] * len(its)))
            show(pathlib.Path(sheets).name, done, given.each, stands)


if __name__ == "__main__":
    main()
