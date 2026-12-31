#!/usr/bin/env python3
"""Does the room's memory stay quiet when only the light changes? The thirteen films in which nothing is put down, four times round, as the lamp sees them (`on_films.py`), with

    dark, grainy          a tenth of the light, the camera's gain up five times and its grain with it: a room at night
    a light that blinks   one small light, three seconds on, three off
    its own light         twenty seconds on, twenty off, bright on the table before it
    the whole light       somebody switches the room's light, every twenty seconds
    dusk                  down to a quarter over the film

    on_light.py FILMS          no model, one minute"""
import os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import numpy as np
from on_films import A_SECOND, HIGH, QUIET, WIDE, in_window, seen
from room_memory import Room

KINDS = "as it is", "dark, grainy", "a light that blinks", "its own light", "the whole light", "dusk"
ROWS, COLUMNS = np.mgrid[0:HIGH, 0:WIDE]


def lit(picture, kind, at, grain):
    picture = picture.astype(np.float32)
    if kind == "dark, grainy":
        picture = (picture * .10 + grain.normal(0, 2.2, picture.shape)) * 5
    if kind == "dusk":
        light = max(.25, 1 - at / 160)
        picture = picture * light + grain.normal(0, 4.5 - 3 * light, picture.shape)
    if int(at / 20) % 2 and kind == "its own light":
        picture = picture * (1 + .9 * np.exp(-(((ROWS - .94 * HIGH) / (.42 * HIGH)) ** 2 + ((COLUMNS - WIDE / 2) / (.39 * WIDE)) ** 2)))
    if int(at / 20) % 2 and kind == "the whole light":
        picture = picture * .45
    return np.clip(picture, 0, 255).astype(np.uint8)


def play(job):
    path, kind, turning = job
    cv2.setNumThreads(1)
    grain, lamp, at, asked, told = np.random.default_rng(5), Room(HIGH, WIDE), 0., [], 0
    for time_round in range(4):
        (pictures, whole, _, y, x), looks = seen(path, 11 + time_round if turning else 0), 0
        high, wide = whole[0].shape
        for n, picture in enumerate(pictures):
            now = at + n / A_SECOND
            picture = lit(picture, kind, now, grain)
            if kind == "a light that blinks" and int(now / 3) % 2:
                row, column = (.25 * high - y[n]) / (.6 * high) * HIGH, (.6 * wide - x[n]) / (.8 * high) * WIDE
                picture = cv2.circle(picture.copy(), (int(column), int(row)), 4, 245, -1)
            said = lamp.see(picture, now, in_window(path.stem, n, y[n], x[n], high, wide))
            looks += bool(said and said[0] == "new" and (time_round or n))
            told += bool(said and said[0] != "new")
        minutes = len(pictures) / A_SECOND / 60
        asked.append(looks / minutes)
        at += len(pictures) / A_SECOND + (0 if kind == "dusk" else 20)
    return kind, turning, asked, told / (4 * minutes)


def main():
    films = pathlib.Path(sys.argv[1])
    with ProcessPoolExecutor(max(1, (os.cpu_count() or 4) // 2)) as pool:
        got = list(pool.map(play, [(films / f"desk-{n}.mp4", kind, turning) for kind in KINDS for turning in (False, True) for n in QUIET]))
    print("| looks a minute, round by round | head still | turning | told without a model, still · turning |\n|---|---|---|---|")
    for kind in KINDS:
        rows = [[one for one in got if one[0] == kind and one[1] == turning] for turning in (False, True)]
        cells = [" · ".join(f"{part:.1f}" for part in np.mean([one[2] for one in row], 0)) for row in rows]
        print(f"| {kind} | {cells[0]} | {cells[1]} | " + " · ".join(f"{np.mean([one[3] for one in row]):.1f}" for row in rows) + " |")


if __name__ == "__main__":
    main()
