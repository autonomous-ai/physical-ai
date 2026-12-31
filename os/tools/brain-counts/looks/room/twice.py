#!/usr/bin/env python3
"""Each desk film twice in a row: does `Person` look again at somebody who does the same a second time?   twice.py FILMS OUT.json
"one …": whoever is largest in the picture has one and the same memory from beginning to end, however often the box is lost; else as `persons` has it, a new one after four seconds."""
import functools, json, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
import cv2
import on_films
from room_memory import Person


class AnyOther(Person):
    """The same, but the time in another known way goes on when it's most like a third one: it counts how long they haven't been as they sat last."""
    resets = 0

    def see(self, grey, box, at):
        if self.at is None or at - self.at > self.gap or not self.ways:
            return super().see(grey, box, at)
        before, passed, other = self.waited, at - self.at, self.other
        said = super().see(grey, box, at)
        if said is None and other is not None and self.other is not None and self.other is not other:
            AnyOther.resets += 1
            self.waited = before + passed
            if self.waited >= self.rest:
                self.now, self.other, self.waited = self.other, None, 0.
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
