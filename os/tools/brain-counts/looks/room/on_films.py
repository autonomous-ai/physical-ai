#!/usr/bin/env python3
"""Both memories over films with a sheet, seen as the lamp sees: a window of the picture that turns as its own head did in two hours of 30 December (a turn of more than 5 of 100 of the
picture in 9 of 100 seconds, of more than 15 in 4; it looks about over 0.6 of a width and 0.3 of a height). Two pictures a second, grey, 128x96.

    on_films.py FILMS SHEETS            FILMS: desk-*.mp4 and thing-*.mp4 (`moves/films-sheets` says from where); SHEETS: the folder with their .csv; boxes.json beside this script:
                                        where somebody is, by YOLOX-tiny, x y w h in shares of the picture and how sure, two pictures a second (on the lamp: the eyes)
        1. things put down, taken away or moved: found by a spot, or by a look at whoever did it, how soon, with the head still and turning
        2. what somebody does, stands up, sits down, takes up something: found by a look at them; and who came
        3. rooms in which nothing happens, ROUNDS times in a row, each time with another turning: how often it still asks once it knows them"""
import csv, json, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import numpy as np
from room_memory import Person, Room

QUIET = "02 03 04 07 12 16 22 25 27 30 31 37 39".split()
HIGH, WIDE, A_SECOND, ROUNDS = 96, 128, 2, 8
BOXES = json.load(open(pathlib.Path(__file__).with_name("boxes.json")))


def turning(seed, many):
    """(rows, columns) aside for each picture, in shares of the picture"""
    r, at, out = np.random.default_rng(seed), np.zeros(2), []
    goal, rest = at, 0
    for _ in range(many):
        if rest <= 0:
            far = r.choice([.08, .2, .35], p=[.5, .35, .15])
            goal, rest = np.clip(at + r.normal(0, 1, 2) * (far * .5, far), (-.14, -.30), (.14, .30)), int(r.integers(3, 24))
        at, rest = at + (goal - at) * .7 + r.normal(0, .002, 2), rest - 1
        out.append(at.copy())
    return np.array(out)


def seen(path, seed, share=.60):
    film, whole, n = cv2.VideoCapture(str(path)), [], 0
    a_second = film.get(cv2.CAP_PROP_FPS) or 25
    while True:
        there, frame = film.read()
        if not there:
            break
        if n / a_second >= len(whole) / A_SECOND:
            whole.append(cv2.cvtColor(frame, cv2.COLOR_BGR2GRAY))
        n += 1
    high, wide = whole[0].shape
    h, w = int(high * share), int(high * share * 4 / 3)
    aside = turning(seed, len(whole)) if seed else np.zeros((len(whole), 2))
    y, x = np.clip((high - h) / 2 - aside[:, 0] * h, 0, high - h), np.clip((wide - w) / 2 - aside[:, 1] * w, 0, wide - w)
    turn = lambda f, a, b: cv2.warpAffine(f, np.float32([[w / WIDE, 0, b], [0, h / HIGH, a]]), (WIDE, HIGH), flags=cv2.INTER_AREA | cv2.WARP_INVERSE_MAP)
    return [turn(f, a, b) for f, a, b in zip(whole, y, x)], whole, turn, y, x


def in_window(name, k, y, x, high, wide, share=.60):
    """the boxes of the last second, as the window has them: a box flickers"""
    h, w, boxes = int(high * share), int(high * share * 4 / 3), BOXES[name]
    out = []
    for bx, by, bw, bh, sure in [b for j in range(max(0, k - 2), k + 1) for b in boxes[min(j, len(boxes) - 1)]]:
        left, top, right, below = (bx * wide - x) / w, (by * high - y) / h, ((bx + bw) * wide - x) / w, ((by + bh) * high - y) / h
        if sure >= .4 and left < 1 and top < 1 and right > 0 and below > 0:
            out.append((max(0, left), max(0, top), min(1, right) - max(0, left), min(1, below) - max(0, top)))
    return out


def persons(name, whole):
    """[(seconds, "first" or "new")], everybody by their own memory; who is gone for four seconds is gone"""
    there, out = [], []
    size = lambda b: b[2] * b[3]
    both = lambda a, b: max(0, min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0])) * max(0, min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1]))
    same = lambda a, b: both(a, b) / (size(a) + size(b) - both(a, b) + 1e-9)
    for k, picture in enumerate(whole):
        at = k / A_SECOND
        for *box, sure in BOXES[name][min(k, len(BOXES[name]) - 1)]:
            if sure < .5 or size(box) < .03:
                continue
            one = max((t for t in there if t[2] < at), key=lambda t: same(t[0], box), default=None)
            if one is None or same(one[0], box) <= .3:
                one = [box, Person(), at]
                there.append(one)
            one[0], one[2] = box, at
            said = one[1].see(picture, box, at)
            if said:
                out.append((at, said))
        there = [t for t in there if at - t[2] < 4]
    return out


def things(job):
    path, sheet, seed = job
    cv2.setNumThreads(1)
    pictures, whole, turn, y, x = seen(path, seed)
    lamp, asks, name = Room(HIGH, WIDE), [], path.stem
    does = [at for at, said in persons(name, whole) if said == "new"]
    for i in range(len(pictures) + 4 * A_SECOND):                       # what lies there at the end goes on lying there
        k = min(i, len(pictures) - 1)
        told = lamp.see(pictures[k], i / A_SECOND, in_window(name, k, y[k], x[k], *whole[0].shape))
        if told and i:
            asks.append((i / A_SECOND, k, *told))
    out = []
    for row in csv.DictReader(open(sheet)):
        if row["kind"] not in ("new", "gone", "moved", "changed", "lit"):
            continue
        begin, end = float(row["from"]), float(row["until"] or float(row["from"]) + 1.5)
        a, b = (cv2.GaussianBlur(whole[min(len(whole) - 1, max(0, int(t * A_SECOND)))], (7, 7), 0).astype(np.float32) for t in (begin - 1, end + .75))
        other, last = np.abs(a - b), min(len(whole) - 1, int((end + 1) * A_SECOND))
        if np.percentile(turn(other, y[last], x[last]), 99.3) <= 25:     # the head looks elsewhere
            continue
        hit = None
        for t, k, _, _, _, spot in asks:
            if spot is None or not begin - .5 <= t <= end + 8:
                continue
            here = turn(other, y[k], x[k])
            if here[spot > 0].mean() > 1.6 * here.mean() + 3:
                hit = t - end
                break
        out.append(hit if hit is not None else next(("them" for t in does if begin - .5 <= t <= end + 8), None))
    return out, sum(a[2] == "new" for a in asks), len(does), len(pictures) / A_SECOND


def doings(job):
    path, sheet = job
    cv2.setNumThreads(1)
    whole = seen(path, 0)[1]
    asks, out = persons(path.stem, whole), {}
    for row in csv.DictReader(open(sheet)):
        if row["kind"] in ("does", "came"):
            begin, end = float(row["from"]), float(row["until"] or float(row["from"]) + 2)
            out.setdefault(row["kind"], []).append(any(begin - .5 <= at <= end + 5 for at, _ in asks))
    seconds = len(whole) / A_SECOND
    chance = [any(t - .5 <= at <= t + 4 for at, _ in asks) for t in range(0, int(seconds) - 6)]
    return out, sum(said == "new" for _, said in asks), seconds, chance


def quiet(path):
    cv2.setNumThreads(1)
    lamp, at, out = Room(HIGH, WIDE), 0., []
    for time_round in range(ROUNDS):
        (pictures, whole, _, y, x), asked = seen(path, 11 + time_round), 0
        for n, picture in enumerate(pictures):
            told = lamp.see(picture, at + n / A_SECOND, in_window(path.stem, n, y[n], x[n], *whole[0].shape))
            asked += bool(told and told[0] == "new" and (time_round or n))
        out.append(asked / (len(pictures) / A_SECOND / 60))
        at += len(pictures) / A_SECOND + 60
    return out


def main():
    films, sheets = map(pathlib.Path, sys.argv[1:3])
    find = lambda name: next(p for p in (sheets / f"{name}.csv", sheets / f"moves-{name}.csv") if p.exists())
    names = sorted(p.stem for p in films.glob("thing-*.mp4"))
    with ProcessPoolExecutor(max(1, (os.cpu_count() or 4) // 2)) as pool:
        for word, seeds in (("its head still", (0,)), ("its head turning", (1, 2, 3))):
            got = list(pool.map(things, [(films / f"{n}.mp4", find(n), s) for n in names for s in seeds]))
            hits = [h for one in got for h in one[0]]
            spots, minutes = [h for h in hits if h not in (None, "them")], sum(g[3] for g in got) / 60
            print(f"{word}: {len(spots)} of {len(hits)} things found by a spot, {np.median(spots):.1f} s behind their end in the middle, {hits.count('them')} more by a look at whoever did it; "
                  f"{sum(g[1] for g in got) / minutes:.1f} spots and {sum(g[2] for g in got) / minutes:.1f} looks at somebody a minute, for {len(hits) / minutes:.1f} things")
        desks = [n for n in sorted(p.stem for p in films.glob("desk-*.mp4"))]
        got = list(pool.map(doings, [(films / f"{n}.mp4", find(n)) for n in desks]))
        for kind, word in (("does", "what somebody does"), ("came", "who came")):
            hits = [h for g in got for h in g[0].get(kind, [])]
            print(f"{word}: {sum(hits)} of {len(hits)} found by a look at them")
        print(f"looks at somebody who was there already: {sum(g[1] for g in got) / (sum(g[2] for g in got) / 60):.1f} a minute; by chance they'd find {100 * np.mean([c for g in got for c in g[3]]):.0f} of 100")
        rounds = np.array(list(pool.map(quiet, [films / f"desk-{n}.mp4" for n in QUIET])))
        print("nothing happens, looks a minute, round by round:", *np.round(rounds.mean(0), 1))


if __name__ == "__main__":
    main()
