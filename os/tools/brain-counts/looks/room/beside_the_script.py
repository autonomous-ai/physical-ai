#!/usr/bin/env python3
"""Is `pai_thought::room_memory` what `room_memory.py` is? Both see the same pictures, those of the films with the head turning as the lamp's did, and what each says of every picture is held against the other's. No model.

    cargo build --release -p pai-thought --example room_memory        (from os/)
    uv run --no-project --with numpy --with opencv-python-headless python -B beside_the_script.py PROGRAM FILMS [HIGHxWIDE]

FILMS: a folder of desk-*.mp4 and thing-*.mp4. The same: the same picture, the same kind, and the middle of the spot at most three points off. One that says it a picture sooner or later than the other is counted by itself."""
import collections, pathlib, subprocess, sys, tempfile, time  # noqa: E401
from concurrent.futures import ProcessPoolExecutor

import cv2
import numpy as np

import on_films
from room_memory import Room


def one(job):
    program, path, seed, high, wide = job
    cv2.setNumThreads(1)
    on_films.HIGH, on_films.WIDE = high, wide
    pictures = on_films.seen(path, seed)[0]
    lamp, script, began = Room(high, wide), {}, time.monotonic()
    for n, picture in enumerate(pictures):
        told = lamp.see(picture, n / on_films.A_SECOND)
        if told:
            spot = np.ones((high, wide)) if told[3] is None else told[3]
            script[n] = told[0], float(told[1]), *(float(at.mean()) for at in np.nonzero(spot))
    took = time.monotonic() - began
    with tempfile.NamedTemporaryFile() as greys:
        greys.write(b"".join(picture.tobytes() for picture in pictures))
        greys.flush()
        done = subprocess.run([program, str(1000 // on_films.A_SECOND), str(high), str(wide), greys.name], capture_output=True, text=True, check=True)
    said = {int(row[0]): (row[1], float(row[2]), float(row[4]), float(row[5])) for row in map(str.split, done.stdout.splitlines())}
    alike = lambda a, b: a[0] == b[0] and abs(a[2] - b[2]) <= 3 and abs(a[3] - b[3]) <= 3  # noqa: E731
    same = {n for n in script if n in said and alike(script[n], said[n])}
    beside = {n for n in script if n not in same and any(n + by in said and n + by not in same and alike(script[n], said[n + by]) for by in (-1, 1))}
    before = collections.Counter((seed, row[1], row[6]) for row in map(str.split, done.stdout.splitlines()))
    return path.stem, seed, len(pictures), len(script), len(said), len(same), len(beside), took / len(pictures) * 1000, done.stderr.strip(), before


def main():
    program, films = sys.argv[1], pathlib.Path(sys.argv[2])
    high, wide = map(int, (sys.argv[3] if len(sys.argv) > 3 else "96x128").split("x"))
    jobs = [(program, path, seed, high, wide) for path in sorted(films.glob("*.mp4")) for seed in (0, 1)]
    with ProcessPoolExecutor(6) as pool:
        rows = list(pool.map(one, jobs))
    for name, seed, *many, took, err, _ in rows:
        if many[1] != many[3] or many[2] != many[3]:
            print(f"{name}, {'turning' if seed else 'still'}: the script {many[1]}, the program {many[2]}, the same {many[3]}, a picture beside {many[4]}")
    all_ = [sum(row[at] for row in rows) for at in range(2, 7)]
    print(f"\n{len(rows)} films, {all_[0]} pictures: the script says {all_[1]}, the program {all_[2]}, the same {all_[3]}, a picture beside {all_[4]}")
    print("the slowest film of the program: " + max((row[-2] for row in rows), key=lambda err: int(err.split(" us each")[0].split()[-1])))
    before = sum((row[-1] for row in rows), collections.Counter())
    for seed, how in ((0, "still"), (1, "turning")):
        print(f"its head {how}, the program can say how the spot was before (was), can't (unsaid), or nothing was known there (past): " + ", ".join(f"{kind} {word} {n}" for (of, kind, word), n in sorted(before.items()) if of == seed))


if __name__ == "__main__":
    main()
