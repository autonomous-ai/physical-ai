#!/usr/bin/env python3
"""Is `pai_thought::person_memory` what `Person` of `room_memory.py` is? Everybody in every film, each picture of them cut by the script and given to both. And is the program's own cut the script's? No model.

    cargo build --release -p pai-thought --example person_memory        (from os/)
    uv run --no-project --with numpy --with opencv-python-headless python -B person_beside_the_script.py PROGRAM FILMS"""
import pathlib, subprocess, sys, tempfile  # noqa: E401
from concurrent.futures import ProcessPoolExecutor

import cv2
import numpy as np

import on_films
import room_memory


def one(job):
    program, path = job
    cv2.setNumThreads(1)
    whole, all_, cuts = on_films.seen(path, 0)[1], [], []

    class Kept(room_memory.Person):
        """keeps what it's given and what it says"""
        def __init__(self):
            super().__init__()
            self.given = []
            all_.append(self)

        def see(self, grey, box, at):
            said = super().see(grey, box, at)
            self.given.append((self.cut(grey, box).astype(np.uint8).tobytes(), at * 1000, box[3] / box[2], said))
            small = cv2.resize(grey, (320, 240), interpolation=cv2.INTER_AREA)         # as large as the lamp's own
            cuts.append((small.tobytes(), box, self.cut(small, box).astype(np.int32)))
            return said
    on_films.Person = Kept
    on_films.persons(path.stem, whole)
    pictures = says = tells = same = 0
    for them in all_:
        with tempfile.NamedTemporaryFile() as cut, tempfile.NamedTemporaryFile("w") as times:
            cut.write(b"".join(one[0] for one in them.given))
            cut.flush()
            times.write("".join(f"{at!r} {float(tall)!r}\n" for _, at, tall, _ in them.given))
            times.flush()
            done = subprocess.run([program, cut.name, times.name], capture_output=True, text=True, check=True).stdout
        script = {(n, one[3]) for n, one in enumerate(them.given) if one[3]}
        told = {(int(line.split()[0]), line.split()[1]) for line in done.splitlines()}
        pictures, says, tells, same = pictures + len(them.given), says + len(script), tells + len(told), same + len(script & told)
    off = []
    if cuts:
        with tempfile.TemporaryDirectory() as folder:
            greys, boxes, out = (pathlib.Path(folder, name) for name in ("greys", "boxes", "out"))
            greys.write_bytes(b"".join(one[0] for one in cuts))
            boxes.write_text("".join(" ".join(repr(float(at)) for at in one[1]) + "\n" for one in cuts))
            subprocess.run([program, "--cut", "240", "320", str(greys), str(boxes), str(out)], check=True)
            theirs = np.frombuffer(out.read_bytes(), np.uint8).reshape(len(cuts), *cuts[0][2].shape).astype(np.int32)
        off = [int(np.abs(one[2] - cut).max()) for one, cut in zip(cuts, theirs)]
    return path.stem, len(all_), pictures, says, tells, same, sum(by > 2 for by in off), max(off, default=0)


def main():
    films = sorted(pathlib.Path(sys.argv[2]).glob("*.mp4"))
    with ProcessPoolExecutor(6) as pool:
        rows = list(pool.map(one, [(sys.argv[1], path) for path in films]))
    for name, _, _, says, tells, same, _, _ in rows:
        if not says == tells == same:
            print(f"{name}: the script {says}, the program {tells}, the same {same}")
    print("{} films, {} people, {} pictures of them: the script says {}, the program {}, the same {}".format(len(rows), *(sum(row[at] for row in rows) for at in range(1, 6))))
    print(f"cut out by the program and by the script, of a picture as large as the lamp's: {sum(row[6] for row in rows)} with a point more than 2 of 255 apart, {max(row[7] for row in rows)} at the most")


if __name__ == "__main__":
    main()
