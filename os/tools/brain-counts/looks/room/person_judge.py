#!/usr/bin/env python3
"""When `Person` (room_memory.py) would look at somebody, for many settings of it, over the desk films. No picture and no word goes out: seconds alone.

    person_judge.py FILMS OUT.json LIKE     LIKE: one of the first setting's values; the others are tried here"""
import functools, itertools, json, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import on_films
from room_memory import Person

MUCH, REST = (.1, .2, .3), (1.5, 2.5, 4.)


def one(path, like):
    cv2.setNumThreads(1)
    whole, out = on_films.seen(path, 0)[1], {}
    for much, rest in itertools.product(MUCH, REST):
        on_films.Person = functools.partial(Person, like=like, much=much, rest=rest)
        out[f"{like} {much} {rest}"] = [[at, said] for at, said in on_films.persons(path.stem, whole)]
    return path.stem, len(whole) / on_films.A_SECOND, out


if __name__ == "__main__":
    films = sorted(pathlib.Path(sys.argv[1]).glob("desk-*.mp4"))
    with ProcessPoolExecutor(os.cpu_count()) as pool:
        got = list(pool.map(one, films, [float(sys.argv[3])] * len(films)))
    json.dump({name: {"seconds": seconds, "asks": asks} for name, seconds, asks in got}, open(sys.argv[2], "w"))
    print(len(got), "films")
