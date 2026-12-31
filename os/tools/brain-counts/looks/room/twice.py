#!/usr/bin/env python3
"""Each desk film twice in a row: does `Person` look again at somebody who does the same a second time?   twice.py FILMS OUT.json"""
import functools, json, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import on_films
from room_memory import Person


def one(path):
    cv2.setNumThreads(1)
    name, whole, out = path.stem, on_films.seen(path, 0)[1], {}
    boxes = on_films.BOXES[name]
    boxes = [boxes[min(k, len(boxes) - 1)] for k in range(len(whole))]
    on_films.BOXES[name] = boxes + boxes
    for rest in (2.5, 4.):
        on_films.Person = functools.partial(Person, rest=rest)
        out[f"0.35 0.2 {rest}"] = [[at, said] for at, said in on_films.persons(name, whole + whole)]
    return name, len(whole) / on_films.A_SECOND, out


if __name__ == "__main__":
    with ProcessPoolExecutor(os.cpu_count()) as pool:
        got = list(pool.map(one, sorted(pathlib.Path(sys.argv[1]).glob("desk-*.mp4"))))
    json.dump({name: {"seconds": seconds, "asks": asks} for name, seconds, asks in got}, open(sys.argv[2], "w"))
    print(len(got), "films")
