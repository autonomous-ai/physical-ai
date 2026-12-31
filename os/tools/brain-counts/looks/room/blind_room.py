#!/usr/bin/env python3
"""Does the room's memory grow blind at one spot? One picture of a room, and at one spot of it one thing after another, each cut out of another film and there for six seconds: each is another, so each should be told as new.
How many are, by how many the spot has had before. No model.

    uv run --no-project --with numpy --with opencv-python-headless python -B blind_room.py FILMS"""
import pathlib, random, sys  # noqa: E401
from concurrent.futures import ProcessPoolExecutor

import cv2
import numpy as np

import on_films
from room_memory import Room

THINGS = 24


def first(path):
    cv2.setNumThreads(1)
    return on_films.seen(path, 0)[0][0]


def plays(given):
    room, things, (top, left), (high, wide) = given
    cv2.setNumThreads(1)
    memory, at, said = Room(*room.shape), 0., []
    grain = np.random.default_rng(1)

    def shows(thing):
        nonlocal at
        told = None
        for _ in range(12):
            picture = room.astype(np.float32).copy()
            if thing is not None:
                picture[top:top + high, left:left + wide] = thing
            picture += grain.normal(0, 1.5, picture.shape)
            answer = memory.see(np.clip(picture, 0, 255).astype(np.uint8), at)
            at += .5
            told = told or answer and answer[0]
        return told
    shows(None)
    for thing in things:
        said.append(shows(thing))
    return said


def main():
    films = sorted(pathlib.Path(sys.argv[1]).glob("*.mp4"))
    with ProcessPoolExecutor(6) as pool:
        greys = [np.asarray(one) for one in pool.map(first, films)]
        jobs, draw = [], random.Random(1)
        for size in ((.18, .14), (.3, .22)):
            for _ in range(12):
                order = draw.sample(range(len(greys)), THINGS + 1)
                room = greys[order[0]]
                high, wide = (int(share * whole) for share, whole in zip(size, room.shape))
                at = draw.randrange(int(.3 * room.shape[0]), int(.6 * room.shape[0])), draw.randrange(int(.25 * room.shape[1]), int(.55 * room.shape[1]))
                things = []
                for other in order[1:]:                                # what has something in it: a bare wall is nothing to find
                    cuts = [(y, x) for y in range(20, room.shape[0] - high - 10, 6) for x in range(20, room.shape[1] - wide - 10, 6)]
                    y, x = max(draw.sample(cuts, 6), key=lambda c: greys[other][c[0]:c[0] + high, c[1]:c[1] + wide].std())
                    things.append(greys[other][y:y + high, x:x + wide])
                jobs.append((room, things, at, (high, wide)))
        got = list(pool.map(plays, jobs))
    print("| things there before | " + " | ".join(("0", "1-2", "3-5", "6-11", "12-23")) + " |\n|---|" + "---:|" * 5)
    for name, rows in (("small", got[:12]), ("larger", got[12:])):
        for word in ("new", "back"):
            cells = []
            for a, b in ((0, 1), (1, 3), (3, 6), (6, 12), (12, 24)):
                all_ = [one for row in rows for one in row[a:b]]
                cells.append(f"{sum(one == word for one in all_)} of {len(all_)}")
            print(f"| {name}, told as {word} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
