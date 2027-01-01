#!/usr/bin/env python3
"""Does a person's memory grow blind? One picture of each of the many people in the films, one after the other, as if they were ways of one person to sit: each is another, so nearly each should be new. How many are, as the ways it knows grow more. No model.

    uv run --no-project --with numpy --with opencv-python-headless python -B blind.py FILMS

Two ways to know: `together`, each point as in ANY way it knows (as `Person` had it until 1 January, 3:00, at .35 and .2), and `alone`, all of them as in ONE way (as it has it)."""
import pathlib, random, sys  # noqa: E401
from concurrent.futures import ProcessPoolExecutor

import cv2
import numpy as np

import on_films
import room_memory


def people(path):
    """the middle picture of everybody in a film, with the box"""
    cv2.setNumThreads(1)
    whole, all_ = on_films.seen(path, 0)[1], []

    class Kept(room_memory.Person):
        def __init__(self):
            super().__init__()
            self.given = []
            all_.append(self)

        def see(self, grey, box, at):
            self.given.append(self.cut(grey, box))
    on_films.Person = Kept
    on_films.persons(path.stem, whole)
    return [(path.stem, one.given[len(one.given) // 2]) for one in all_ if len(one.given) > 5]


def main():
    films = sorted(pathlib.Path(sys.argv[1]).glob("*.mp4"))
    with ProcessPoolExecutor(6) as pool:
        got = [one for some in pool.map(people, films) for one in some]
    # One of each film: two boxes of one film may be the same person.
    ones = list({name: cut for name, cut in got}.values())
    rows = {"together": {}, "alone": {}}
    for seed in range(4):
        random.Random(seed).shuffle(ones)
        them = room_memory.Person()
        ways = [room_memory.View(cut, 0, them.box, them.window) for cut in ones]
        for many in (1, 2, 3, 5, 10, 20, 40):
            for at in range(many, min(len(ways), many + 12)):
                alike = [them.alike(ways[at], way) for way in ways[:many]]
                together, alone = (np.maximum.reduce(alike) < .35).mean(), min((one < them.like).mean() for one in alike)
                rows["together"].setdefault(many, []).append(together >= .2)
                rows["alone"].setdefault(many, []).append(alone >= them.much)
    print(f"{len(ones)} people, one of each film\\n".replace("\\n", "\n") + "\n| ways it knows | " + " | ".join(map(str, rows["alone"])) + " |\n|---|" + "---:|" * len(rows["alone"]))
    for how, by in rows.items():
        print(f"| somebody else is new, {how} | " + " | ".join(f"{sum(one)} of {len(one)}" for one in by.values()) + " |")


if __name__ == "__main__":
    main()
