#!/usr/bin/env python3
"""Which picture is worth a look? The small look is asked wherever one cell of 192 is another than at the last look: 206 an hour among people, and 114 of them said "changed: no" (31 December, #13331, 8246635975). What do other rules
save, and what do they lose? By films, without a model.

    uv run --no-project --with numpy python which_is_another.py calm FOLDER [--rules …]                a folder of long recordings, somebody at a table all the time
    uv run --no-project --with numpy python which_is_another.py told FOLDER SHEETS [--rules …]         films with a sheet of what happens: `from,until,kind,words,act,what`
    uv run --no-project --with numpy python which_is_another.py --test

**Rules**, each no sooner than ten seconds behind the last look, as the program:
- `today`       any cell is another than in the picture last asked of (`another.rs`, rebuilt here by reading)
- `picture`     and than in every one of the last 32 asked of, picture by picture
- `cell`        a cell that looks as it did in none of them, by its mean brightness
- `quad`        the same, by its four quarters
- `rest`, `cellrest`, `quadrest`   and it's the same as one and two seconds before; half the picture at once counts as it is

**`calm`** lays a plain patch of 10 or 14 points, 45 lighter or darker than what lies there, into the lower half at twelve times of each recording, and it stays: how long until a look is asked by which it could be found? The model is taken
to say "no" each time, which is the hardest for a memory: on the lamp a "yes" begins it anew.
*It can't show* what a lamp sees in a room with nobody at the desk, nor whether the model finds what it's asked of."""
import argparse, collections, copy, csv, multiprocessing, pathlib, random, subprocess, sys  # noqa: E401

import numpy as np

WIDE, HIGH, CELL, STEP, EVERY_S, KEPT, HALF = 160, 120, 10, 8, 10, 32, 96
RULES = ("today", "picture", "cell", "quad", "rest", "cellrest", "quadrest")
HAPPENS = ("came", "left", "new", "gone", "moved", "changed")
LEAD_S = 15


def frames(path, fps, since=0, long=None):
    """Small and grey, as `Grey` has them, in the lamp's own frame."""
    shape = f"fps={fps},scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,scale={WIDE}:{HIGH}:flags=area,format=gray"
    done = subprocess.run(["ffmpeg", "-v", "error", "-ss", str(since), "-i", str(path), *(["-t", str(long)] if long else []), "-vf", shape, "-f", "rawvideo", "-"], capture_output=True, check=True)
    return np.frombuffer(done.stdout, np.uint8).reshape(-1, HIGH, WIDE).astype(np.int32)


def lies_on(one, other):
    def apart(by):
        right, down = by
        return int(np.abs(one[CELL:HIGH - CELL, CELL:WIDE - CELL] - other[CELL + down:HIGH - CELL + down, CELL + right:WIDE - CELL + right]).sum())
    best = (apart((0, 0)), (0, 0))
    while True:
        right, down = best[1]
        beside = [(right + 1, down), (right - 1, down), (right, down + 1), (right, down - 1)]
        near = min((apart(by), by) for by in beside if max(map(abs, by)) < CELL)
        if near[0] >= best[0]:
            return best[1]
        best = near


def others(one, other, quarters=False):
    """Which of the 12 by 16 cells show something else."""
    size = CELL // 2 if quarters else CELL
    right, down = lies_on(one, other)
    rim_y, rim_x = abs(down) + 1, abs(right) + 1
    counts = np.zeros((HIGH, WIDE), bool)
    counts[rim_y:HIGH - rim_y, rim_x:WIDE - rim_x] = True
    whole = lambda each: each.reshape(HIGH // size, size, WIDE // size, size).sum((1, 3))  # noqa: E731
    sums = []
    for x in (right - 1, right, right + 1):
        for y in (down - 1, down, down + 1):
            top, low, left, far = max(0, -y), min(HIGH, HIGH - y), max(0, -x), min(WIDE, WIDE - x)
            by = np.zeros((HIGH, WIDE), np.int32)
            by[top:low, left:far] = one[top:low, left:far] - other[top + y:low + y, left + x:far + x]
            sums.append(whole(np.where(counts, by, 0)))
    step = STEP * whole(counts)
    found = (step > 0) & ((np.min(sums, 0) >= step) | (np.max(sums, 0) <= -step))
    return found.reshape(HIGH // CELL, 2, WIDE // CELL, 2).any((1, 3)) if quarters else found


class Looks:
    def __init__(self, rule):
        self.rule, self.asked_of, self.last, self.asks = rule, [], -EVERY_S, []

    def sees(self, now_s, at):
        """`at(second)` gives the picture of then."""
        if now_s - self.last < EVERY_S:
            return
        now, rule = at(now_s), self.rule
        if not self.asked_of:
            asks = True
        elif rule == "picture":
            asks = all(others(now, one).any() for one in reversed(self.asked_of))
        else:
            new = others(now, self.asked_of[-1])
            if rule.startswith(("cell", "quad")):
                for one in reversed(self.asked_of[:-1]):
                    if not new.any():
                        break
                    new &= others(now, one, rule.startswith("quad"))
            if rule.endswith("rest") and new.sum() < HALF:
                for ago in (1, 2):
                    new &= ~others(now, at(now_s - ago))
            asks = new.any()
        if asks:
            self.asked_of, self.last = [*self.asked_of, now][-KEPT:], now_s
            self.asks.append(now_s)


def calm(job):
    path, rule = job
    film, looks, dice, waits = frames(path, 1, 60, 840), Looks(rule), random.Random(path.name[:6]), []
    if len(film) < 200:
        return rule, None, []
    laid = {dice.randrange(120, len(film) - 40) for _ in range(12)}
    for now in range(2, len(film)):
        if now in laid:
            then, size = copy.deepcopy(looks), dice.choice((10, 14))
            x, y = dice.randrange(12, WIDE - 28), dice.randrange(50, HIGH - 26)
            there = film[now][y:y + size, x:x + size].mean()
            then.asks = []

            def with_it(second, now=now, x=x, y=y, size=size, there=there):
                picture = film[second]
                if second >= now:
                    picture = picture.copy()
                    picture[y:y + size, x:x + size] = there + (45 if there < 128 else -45)
                return picture
            for later in range(now, now + 40):
                then.sees(later, with_it)
                if then.asks:
                    break
            waits.append(then.asks[0] - now if then.asks else None)
        looks.sees(now, film.__getitem__)
    return rule, len(looks.asks) * 3600 / len(film), waits


def told(job):
    path, sheet, rule = job
    film, looks = frames(path, 3), Looks(rule)
    film = np.concatenate([np.repeat(film[:1], LEAD_S * 3, 0), film])
    for n in range(len(film)):
        looks.sees(n / 3, lambda second: film[max(0, min(len(film) - 1, round(second * 3)))])
    end, out = len(film) / 3 - LEAD_S, []
    with open(sheet, newline="", encoding="utf-8") as rows:
        for row in csv.DictReader(rows):
            since = float(row["from"])
            if row["kind"] in HAPPENS and 0.5 < since <= end - 10:
                out.append((row["kind"], next((at - LEAD_S - since for at in looks.asks if at >= since + LEAD_S), None)))
    return rule, len(looks.asks), len(film) / 3, out


def test():
    flat = np.full((HIGH, WIDE), 100, np.int32)
    cup = flat.copy()
    cup[60:70, 50:60] = 140
    assert not others(flat, flat).any() and others(cup, flat).sum() == 1 and others(cup, flat)[6, 5]
    # Breathing with the arm moves everything a little, and that's no change.
    room = np.random.default_rng(1).integers(0, 255, (HIGH // 5, WIDE // 5)).repeat(5, 0).repeat(5, 1).astype(np.int32)
    assert not others(np.roll(room, 3, 1), room).any() and others(np.roll(room, 40, 1), room).sum() > HALF
    # As bright as what lay there, and another pattern: the quarters see it, the mean doesn't.
    chess = flat.copy()
    chess[60:65, 50:55] = chess[65:70, 55:60] = 160
    chess[60:65, 55:60] = chess[65:70, 50:55] = 40
    assert not others(chess, flat).any() and others(chess, flat, True).sum() == 1

    def play(rule, shows):
        looks = Looks(rule)
        for second in range(len(shows)):
            looks.sees(second, shows.__getitem__)
        return looks.asks
    hand = flat.copy()
    hand[90:100, 100:110] = 160
    # A hand from here to there and back, each for ten seconds: asked each time today, twice with a memory.
    there = ([flat] * 10 + [hand] * 10) * 3
    assert play("today", there) == [0, 10, 20, 30, 40, 50] and play("cell", there) == play("quad", there) == play("picture", there) == [0, 10]
    # What moves on each second counts for nothing until it lies still.
    walks = [flat] * 10 + [np.roll(cup, 20 * n, 1) for n in range(5)] + [cup] * 10
    assert play("today", walks) == [0, 10] and play("rest", walks) == [0, 17]
    # A cup where a hand of the same brightness had been a while ago: by its mean it's known.
    grip = flat.copy()
    grip[60:65, 50:55] = grip[65:70, 55:60] = 180
    grip[60:65, 55:60] = grip[65:70, 50:55] = 100
    hidden = [flat] * 10 + [grip] * 10 + [hand] * 10 + [cup] * 5
    assert play("today", hidden) == play("quad", hidden) == [0, 10, 20, 30] and play("cell", hidden) == [0, 10, 20]
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("what", nargs="?", choices=("calm", "told"))
    given.add_argument("folder", nargs="?", type=pathlib.Path)
    given.add_argument("sheets", nargs="?", type=pathlib.Path)
    given.add_argument("--rules", default=",".join(RULES))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.folder or given.what == "told" and not given.sheets:
        sys.exit(__doc__)
    rules = given.rules.split(",")
    if set(rules) - set(RULES):
        sys.exit("no such rule: " + ", ".join(sorted(set(rules) - set(RULES))))
    with multiprocessing.Pool(max(1, multiprocessing.cpu_count() // 2)) as many:
        if given.what == "calm":
            films = [path for path in sorted(given.folder.iterdir()) if path.is_file()]
            done = many.map(calm, [(path, rule) for path in films for rule in rules], chunksize=1)
            print("| a look is asked by | asks an hour | the thing asked of within 10 s | within 20 | never within 40 | of |\n|---|---:|---:|---:|---:|---:|")
            for rule in rules:
                mine = [one for one in done if one[0] == rule and one[1] is not None]
                waits = [wait for one in mine for wait in one[2]]
                within = lambda most: sum(wait is not None and wait <= most for wait in waits)  # noqa: E731,B023
                print(f"| {rule} | {sum(one[1] for one in mine) / max(1, len(mine)):.0f} | {within(10)} | {within(20)} | {waits.count(None)} | {len(waits)} |")
            return None
        films = [(path, given.sheets / f"{path.stem}.csv") for path in sorted(given.folder.glob("*.mp4")) if (given.sheets / f"{path.stem}.csv").exists()]
        done = many.map(told, [(*film, rule) for film in films for rule in rules], chunksize=1)
        print(f"{len(films)} films\n\n| a look is asked by | asks an hour | " + " | ".join(f"{kind}: within 5 s · 10.4 s · of" for kind in HAPPENS) + " |\n|---|---:|" + "---:|" * len(HAPPENS))
        for rule in rules:
            mine = [one for one in done if one[0] == rule]
            waits = collections.defaultdict(list)
            for one in mine:
                for kind, wait in one[3]:
                    waits[kind].append(wait)
            cell = lambda each: f"{sum(w is not None and w <= 5 for w in each)} · {sum(w is not None and w <= 10.4 for w in each)} · {len(each)}"  # noqa: E731
            print(f"| {rule} | {sum(one[1] for one in mine) * 3600 / sum(one[2] for one in mine):.0f} | " + " | ".join(cell(waits[kind]) for kind in HAPPENS) + " |")
    return None


if __name__ == "__main__":
    main()
