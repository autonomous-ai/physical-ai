#!/usr/bin/env python3
"""Each desk film twice in a row: does `Person` look again at somebody who does the same a second time?   twice.py FILMS OUT.json
"one …": whoever is largest in the picture has one and the same memory from beginning to end, however often the box is lost; else as `persons` has it, a new one after four seconds."""
import functools, json, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import on_films
from room_memory import Person


class AnyOther(Person):
    """The same, but "back" goes by how long they haven't been as they sat last, moving or not: the first time 2.5 s unlike all it knows is enough, and only the
    last picture of them is kept; so the second time they needn't stay in just that one for 2.5 s more."""
    resets, away = 0, 0.

    def see(self, grey, box, at):
        passed = 0. if self.at is None or at - self.at > self.gap else at - self.at
        now = self.now
        said = super().see(grey, box, at)
        as_last = self.now is now and said is None and self.other is None and self.since == 0.
        self.away = 0. if as_last or said or not passed else self.away + passed
        if said is None and self.other is not None and self.away >= self.rest:
            AnyOther.resets += 1
            self.now, self.other, self.waited, self.away = self.other, None, 0., 0.
            return "back"
        return said


def one(path):
    cv2.setNumThreads(1)
    name, whole, out = path.stem, on_films.seen(path, 0)[1], {}
    boxes = on_films.BOXES[name]
    boxes = [boxes[min(k, len(boxes) - 1)] for k in range(len(whole))]
    on_films.BOXES[name] = boxes + boxes
    for rest in (2.5, 4.):
        on_films.Person = functools.partial(Person, rest=rest)
        out[f"0.35 0.2 {rest}"] = [[at, said] for at, said in on_films.persons(name, whole + whole)]
        for word, kind in (("one", Person), ("any", AnyOther)):
          largest = kind(rest=rest)
          out[f"{word} 0.35 0.2 {rest}"] = []
          for k, picture in enumerate(whole + whole):
              there = [box for box in on_films.BOXES[name][k] if box[4] >= .5 and box[2] * box[3] >= .03]
              said = there and largest.see(picture, max(there, key=lambda box: box[2] * box[3])[:4], k / on_films.A_SECOND)
              if said:
                out[f"{word} 0.35 0.2 {rest}"].append([k / on_films.A_SECOND, said])
    out["resets"] = AnyOther.resets
    AnyOther.resets = 0
    return name, len(whole) / on_films.A_SECOND, out


if __name__ == "__main__":
    with ProcessPoolExecutor(os.cpu_count()) as pool:
        got = list(pool.map(one, sorted(pathlib.Path(sys.argv[1]).glob("desk-*.mp4"))))
    json.dump({name: {"seconds": seconds, "asks": asks} for name, seconds, asks in got}, open(sys.argv[2], "w"))
    print(len(got), "films")
