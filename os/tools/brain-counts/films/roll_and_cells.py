#!/usr/bin/env python3
"""The lamp's own head rolls a little and nothing in the room moves. In how many cells do the two pictures differ, by the lamp's own measure?

    uv run --no-project --with numpy python roll_and_cells.py FOLDER      FOLDER: films, looked for in all of it; needs ffmpeg

One picture of each film, a second in, against itself turned about its middle; both cut alike, so that no edge shows. `differs` is `when_to_look.py`'s, which is `another.rs`, number
by number: it lays the two on each other first, across and down, and a roll is just what that can't undo. Two pictures are "the same place" up to a roll of 4.9 degrees
(`SAME_PLACE`, 0.05 of the picture's height of 97.6 degrees, `Pose::moved`). It says nothing of how often the head rolls that far, nor of its rise."""
import pathlib, statistics, subprocess, sys  # noqa: E401
from concurrent.futures import ThreadPoolExecutor

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from when_to_look import HIGH, WIDE, differs  # noqa: E402

ROLLS = (0, 0.25, 0.5, 1, 2, 3, 4.8)


def turned(film, by):
    way = (f"scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,rotate={by}*PI/180:bilinear=1,crop=1100:620,"
           f"scale={WIDE}:{HIGH}:flags=area,format=gray")
    out = subprocess.run(["ffmpeg", "-v", "error", "-ss", "1", "-i", str(film), "-frames:v", "1", "-vf", way, "-f", "rawvideo", "-"], capture_output=True).stdout
    return np.frombuffer(out, np.uint8).reshape(HIGH, WIDE).astype(np.int32) if len(out) == WIDE * HIGH else None


def one(film):
    pictures = [turned(film, by) for by in ROLLS]
    return None if any(picture is None for picture in pictures) else [differs(pictures[0], picture) for picture in pictures]


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with ThreadPoolExecutor(6) as many:
        rows = [row for row in many.map(one, sorted(pathlib.Path(sys.argv[1]).rglob("*.mp4"))) if row]
    if not rows:
        sys.exit("no film that can be read")
    print(f"{len(rows)} films, of 100 cells\n| roll, degrees | in the middle | most | 3 and more | 10 and more | 50 and more |\n|---:|---:|---:|---:|---:|---:|")
    for by, cells in zip(ROLLS, zip(*rows)):
        print(f"| {by} | {statistics.median(cells):.0f} | {max(cells)} | " + " | ".join(str(sum(cell >= least for cell in cells)) for least in (3, 10, 50)) + " |")
