#!/usr/bin/env python3
"""What could the room's memory lose? Drawn things come and go in ten drawn rooms, and each coming and going has to be told, at its own place (L on #13392, 1 January).

    python3 -B what_it_loses.py          no model, no film, half a minute; needs what `room_memory.py` needs

Every step after the first is one or two moments: a thing that wasn't there a step ago, or one that is gone. A moment is told if `see` answers, within its step, with a spot that covers its
place. Whether it says "new" or "back" is printed and not judged. Two pictures a second, `Room` as it stands, the head still and turning.

**Bar: every moment told, in each scene, in ten rooms of ten with the head still; at least nine with it turning.** Exit 1 if one misses.
**What it can't show:** real things, light, people, and how often it asks for nothing."""
import concurrent.futures, sys  # noqa: E401

import cv2
import numpy as np
from room_memory import Room

HIGH, WIDE, THING, ROOMS = 96, 128, (18, 14), 10
PLACES = {"L": (95, 115), "R": (95, 175), "E": (95, 189)}             # E: whole in the picture, near its side
TURNS = [(50, 80), (50, 86), (54, 76), (47, 84)]
SCENES = {"one comes": ((6, ""), (10, "L")), "two at once": ((6, ""), (10, "LR")), "the second 0.5 s after the first": ((6, ""), (.5, "L"), (10, "LR")), "the second 1 s after": ((6, ""), (1, "L"), (10, "LR")),
          "the second 3 s after": ((6, ""), (3, "L"), (10, "LR")), "it comes and goes": ((6, ""), (10, "L"), (10, "")), "it comes, goes and comes back": ((6, ""), (10, "L"), (10, ""), (10, "L")),
          "it was there, goes, comes back, goes again": ((10, "L"), (10, ""), (10, "L"), (10, "")),
          "one thing in another's place": ((6, ""), (10, "L"), (10, "l")), "near the side of the picture": ((6, ""), (10, "E"), (10, "")),
          "a bare table, it comes and goes": ((6, ""), (10, "L"), (10, "")), "a bare table, it was there and goes": ((10, "L"), (10, "")), "a bare table, two of three go": ((10, "LRE"), (10, "R"))}


def room(seed, bare=False):
    """a drawn room; `bare`: all about the things is one even, slightly grained table"""
    drawn = cv2.GaussianBlur(np.random.default_rng(seed).uniform(0, 255, (200, 300)).astype(np.float32), (0, 0), 4)
    drawn = np.clip((drawn - drawn.mean()) * 6 + 128, 0, 255)
    if bare:
        drawn[80:130] = 150 + np.random.default_rng(seed + 100).normal(0, 1.5, (50, 300))
    return drawn


def play(job):
    """[(what happened, "new", "back" or None)] of one scene in one room"""
    scene, seed, turning = job
    empty, lamp, at, n, moments, before = room(seed, scene.startswith("a bare")), Room(HIGH, WIDE), 0.0, 0, [], None
    for seconds, there in SCENES[scene]:
        picture = empty.copy()
        for place in there:
            y, x = PLACES[place.upper()]
            picture[y:y + THING[0], x:x + THING[1]] = 235
            if place.islower():                                        # another thing
                picture[y + 6:y + 12, x:x + THING[1]] = 20
            else:
                picture[y:y + THING[0], x:x + 6] = 20
        if before is not None:
            moments += [[place, "is another" if place.lower() in there else "comes" if place in there else "goes", None] for place in PLACES if (place in there) != (place in before)]
        before = there
        for _ in range(int(seconds * 2)):
            top, left = TURNS[n // 6 % len(TURNS)] if turning else TURNS[0]
            n, at = n + 1, at + .5
            told = lamp.see(picture[top:top + HIGH, left:left + WIDE].astype(np.uint8), at)
            if not told or told[3] is None:
                continue
            for place, (y, x) in PLACES.items():
                spot = told[3][y - top:y - top + THING[0], x - left:x - left + THING[1]]
                waits = [moment for moment in moments if moment[0] == place and moment[2] is None]
                if waits and spot.mean() > .2:
                    waits[-1][2] = told[0]
    return moments


def main():
    jobs = [(scene, seed, turning) for scene in SCENES for turning in (False, True) for seed in range(ROOMS)]
    with concurrent.futures.ProcessPoolExecutor(3) as many:
        got = dict(zip(jobs, many.map(play, jobs)))
    missed = []
    print(f"| told, of {ROOMS} rooms | head still | turning |\n|---|---|---|")
    for scene in SCENES:
        cells = []
        for turning in (False, True):
            rooms, words = [got[scene, seed, turning] for seed in range(ROOMS)], []
            for n, (place, what, _) in enumerate(rooms[0]):
                kinds = [one[n][2] for one in rooms if one[n][2]]
                words.append(f"{place} {what}: {len(kinds)}" + (f" ({', '.join(sorted(set(kinds)))})" if kinds else ""))
                if len(kinds) < (ROOMS - 1 if turning else ROOMS):
                    missed.append(f"{scene}, {place} {what}, {'turning' if turning else 'still'}: {len(kinds)}")
            cells.append(" · ".join(words))
        print(f"| {scene} | {' | '.join(cells)} |")
    print(f"\n**{'MISSED: ' + '; '.join(missed) if missed else 'HELD'}**")
    return bool(missed)


if __name__ == "__main__":
    sys.exit(main())
