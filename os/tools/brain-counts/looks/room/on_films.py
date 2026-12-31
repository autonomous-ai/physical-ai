#!/usr/bin/env python3
"""The room memory over films with a sheet, seen as the lamp sees: a window of the picture that turns as its own head did in two hours of 30 December (a turn of more than 5 of 100 of the
picture in 9 of 100 seconds, of more than 15 in 4; it looks about over 0.6 of a width and 0.3 of a height). Two pictures a second, grey, 128x96.

    on_films.py FILMS SHEETS            FILMS: desk-*.mp4 and thing-*.mp4 (`moves/films-sheets` says from where); SHEETS: the folder with their .csv
        1. things put down, taken away or moved: found, how soon, with the head still and turning
        2. rooms in which nothing happens, three times in a row, each time with another turning: how often it still asks once it knows them"""
import csv, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import numpy as np
from room_memory import Room

QUIET = "02 03 04 07 12 16 22 25 27 30 31 37 39".split()
HIGH, WIDE, A_SECOND = 96, 128, 2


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


def things(job):
    path, sheet, seed = job
    cv2.setNumThreads(1)
    pictures, whole, turn, y, x = seen(path, seed)
    lamp, asks = Room(HIGH, WIDE), []
    for i in range(len(pictures) + 4 * A_SECOND):                       # what lies there at the end goes on lying there
        k = min(i, len(pictures) - 1)
        told = lamp.see(pictures[k], i / A_SECOND)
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
        out.append(hit)
    return out, sum(a[2] == "new" for a in asks), len(pictures) / A_SECOND


def quiet(path):
    cv2.setNumThreads(1)
    lamp, at, out = Room(HIGH, WIDE), 0., []
    for time_round in range(3):
        pictures, asked = seen(path, 11 + time_round)[0], 0
        for n, picture in enumerate(pictures):
            told = lamp.see(picture, at + n / A_SECOND)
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
            hits = [h for one, _, _ in got for h in one]
            found = [h for h in hits if h is not None]
            print(f"{word}: {len(found)} of {len(hits)} things found, {np.median(found):.1f} s behind their end in the middle; {sum(g[1] for g in got) / (sum(g[2] for g in got) / 60):.1f} looks a minute, {len(hits) / (sum(g[2] for g in got) / 60):.1f} things")
        rounds = np.array(list(pool.map(quiet, [films / f"desk-{n}.mp4" for n in QUIET])))
        print("nothing happens, looks a minute the first, second and third time round:", *np.round(rounds.mean(0), 1))


if __name__ == "__main__":
    main()
