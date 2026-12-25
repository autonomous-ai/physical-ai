# Learned from: https://commons.wikimedia.org/wiki/File:The_Skeleton_Dance_%281929%29.webm
# 154.875–164.875 s, Walt Disney, 1929, US public domain. Adapt the half-second
# footfalls and the change from bent knees to long kicks to a single lamp.
import math
import random

from pai_act.flow import Flow, glow


async def skeleton_dance(robot, size=1.0, speed=1.0):
    """Shuffles low, rattles up tall and kicks to either side as white ribs rattle round a dark ring."""
    side = random.choice((-1, 1))

    ivory = (1, 0.95, 0.82)

    def ribs(beat, pixel):
        # Four pairs of white ribs. Each joint lights before the next as they
        # travel. A whole pair stays bright as the one behind it falls dark.
        arc = min(pixel, 32 - pixel)
        wave = (1 + math.cos(math.pi / 2 * (arc - side * beat * 2))) / 2
        shine = 0.02 + 0.98 * wave**2
        return tuple(shine * channel for channel in ivory)

    dance = Flow(
        body=[
            # Gather, then shuffle forward with the knees knocking.
            (0.7, {"elbow": 6, "nod": -4, "turn": -6 * side}),
            (2.9, {"turn": 4 * side, "shoulder": -17, "elbow": -22, "nod": 12, "dip": 3, "sway": 6}),
            (4.6, {"shoulder": 2, "elbow": 0, "turn": -8 * side, "nod": -9}),
            (5.5, {"shoulder": 6, "elbow": 5, "turn": 0, "nod": -6, "dip": 4}),
            # A high strut. The base turns first and the chin arrives on the beat.
            (7.8, {"shoulder": 20, "elbow": 25, "nod": 9, "turn": 7 * side}),
            (9.6, {"shoulder": 11, "elbow": 7, "nod": -10, "turn": -7 * side, "sway": 4}),
            (10.7, {"shoulder": 0, "elbow": -5, "turn": 4 * side, "dip": 1, "sway": 0}),
            # Long, alternating kicks, then one much deeper bend before the last rise.
            (11.8, {"turn": -19 * side, "shoulder": 14, "elbow": 10, "nod": 13}),
            (12.8, {"turn": 2 * side, "shoulder": -1, "elbow": -6, "nod": -6}),
            (13.8, {"turn": 20 * side, "shoulder": 15, "elbow": 11, "nod": 15}),
            (15, {"turn": -9 * side, "shoulder": -10, "elbow": -12, "nod": 5, "dip": 0}),
            (15.8, {"turn": -15 * side, "shoulder": -5, "elbow": -29, "nod": -16}),
            (16.15, {"turn": -10 * side, "nod": -16}),
            (17.2, {"turn": 10 * side, "shoulder": 6, "elbow": -8, "nod": 1}),
            (18.55, {"turn": 2 * side, "shoulder": 20, "elbow": 20, "nod": 16}),
            (19.7, {}),
        ],
        light=[
            (0, ribs), (10.9, glow(ivory, 0.16), 0.35),
            (11.45, glow(ivory), 0.55), (12, ribs, 0.55),
            (13.45, glow(ivory), 0.55), (14, ribs, 0.6),
            (15.15, glow(ivory, 0.04), 0.6), (16.15, ribs, 0.9),
            (18, glow(ivory), 0.8), (18.95, glow(ivory, 0.32), 1),
        ],
        beat=0.497 / speed, size=size,
    )
    await dance.play(robot, "white")
