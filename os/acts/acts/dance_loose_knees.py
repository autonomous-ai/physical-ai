# The hips swing from side to side, two beats each way: up through the middle, down into each side with a nod, and each side
# has its colour. Then the head sinks and broods, still swinging, and everything flings itself up. Beats of 0.36 s.
import math

from pai_act.flow import Flow

VIOLET, GOLD, WHITE = (0.4, 0.0, 1.0), (1.0, 0.5, 0.0), (1.0, 0.85, 0.62)
# beat it lands on each side, and which one as one sees it: -1 left, 1 right
HITS = [(1.7, 1), (3.5, -1), (5.8, 1), (7.5, -1), (9.8, 1), (11.8, -1), (13.6, 1), (15.8, -1), (18.2, 1),
        (20.8, -1), (22.4, 1), (24.1, -1), (26.5, 1), (29.0, -1)]  # fmt: skip
TOP, BOW = 31.1, 36.2


async def dance_loose_knees(robot, size=1.0, speed=1.0):
    """Swings its hips from side to side, violet and gold, nods on each side, broods low, then flings itself up tall and takes a bow."""
    await Flow(
        body=[
            (1.7, {"turn": -9, "tilt": -7, "shoulder": 0, "elbow": -8, "nod": -8}),
            (2.6, {"turn": 2, "tilt": 2, "shoulder": 0, "elbow": 3, "nod": 6}),
            (3.5, {"turn": 14, "tilt": 11, "shoulder": 0, "elbow": -5, "nod": -5}),
            (4.6, {"turn": 0, "tilt": 0, "shoulder": 1, "elbow": 9, "nod": 8}),
            (5.8, {"turn": -14, "tilt": -11, "shoulder": 2, "elbow": 2, "nod": -3}),
            (6.6, {"turn": -2, "tilt": -2, "shoulder": 2, "elbow": 12, "nod": 9}),
            (7.5, {"turn": 10, "tilt": 8, "shoulder": 2, "elbow": 2, "nod": -3}),
            (8.6, {"turn": -4, "tilt": -3, "shoulder": 2, "elbow": 11, "nod": 8}),
            (9.8, {"turn": -17, "tilt": -14, "shoulder": 2, "elbow": 1, "nod": -4}),
            (10.8, {"turn": -2, "tilt": -2, "shoulder": 1, "elbow": 8, "nod": 7}),
            (11.8, {"turn": 12, "tilt": 10, "shoulder": 0, "elbow": -5, "nod": -6}),
            (12.7, {"turn": -2, "tilt": -2, "shoulder": 1, "elbow": 9, "nod": 8}),
            (13.6, {"turn": -16, "tilt": -13, "shoulder": 2, "elbow": 3, "nod": -2}),
            (14.7, {"turn": -2, "tilt": -2, "shoulder": 2, "elbow": 15, "nod": 10}),
            (15.8, {"turn": 12, "tilt": 10, "shoulder": 3, "elbow": 7, "nod": -1}),
            (17, {"turn": -4, "tilt": -3, "shoulder": 2, "elbow": 12, "nod": 8}),
            (18.2, {"turn": -19, "tilt": -15, "shoulder": 0, "elbow": -3, "nod": -6}),
            (19.5, {"turn": -2, "tilt": -1, "shoulder": -3, "elbow": -4, "nod": -3}),
            (20.8, {"turn": 16, "tilt": 13, "shoulder": -6, "elbow": -15, "nod": -15}),
            (21.6, {"turn": 6, "tilt": 5, "shoulder": -6, "elbow": -9, "nod": -7}),
            (22.4, {"turn": -4, "tilt": -3, "shoulder": -6, "elbow": -12, "nod": -14}),
            (23.3, {"turn": 6, "tilt": 5, "shoulder": -8, "elbow": -11, "nod": -9}),
            (24.1, {"turn": 16, "tilt": 13, "shoulder": -9, "elbow": -18, "nod": -17}),
            (26.5, {"turn": -15, "tilt": -13, "shoulder": 10, "elbow": 19, "nod": 13}),
            (27.6, {"turn": -4, "tilt": -2, "shoulder": 5, "elbow": 6, "nod": -3}),
            (29, {"turn": 15, "tilt": 13, "shoulder": 11, "elbow": 21, "nod": 13}),
            (30.1, {"turn": 7, "tilt": 4, "shoulder": 6, "elbow": 9, "nod": -3}),
            (31.8, {"turn": 0, "tilt": 0, "shoulder": 15, "elbow": 25, "nod": 16}),
            (33.5, {"shoulder": 16, "elbow": 26, "nod": 17}),
            (35.6, {"shoulder": 10, "elbow": 8, "nod": -15}),
            (36.6, {"elbow": 6, "nod": -16}),
            (38.4, {}),
        ],
        light=[(0, hits, 0.4)],
        beat=min(0.5, 0.3564 / speed),
        size=min(size, 1.1),
        follow=0.3,
    ).play(robot, "purple")


def hits(beat, i):
    if beat >= TOP:  # white opens from the top to all the ring, and sinks with the bow
        far = abs((i + 16) % 32 - 16) / 16
        sunk = 0.6 * math.exp(-(((beat - BOW) / 1.2) ** 2))
        return tuple(c * (0.3 + 0.7 * min(1.0, max(0.0, (beat - TOP) * 1.4 - far)) - 0.4 * sunk) for c in WHITE)
    at, side = next(((at, side) for at, side in reversed(HITS) if beat >= at - 0.8), (0, 0))
    since = beat - at
    hit = math.exp(-((since / 0.5) ** 2)) if since < 0 else math.exp(-since / 1.1)
    # Pixel 16 is the bottom of the ring, 8 its right and 24 its left as one sees them.
    spot = max(0.0, math.cos(math.pi * (i - 16 + 8 * side) / 16)) ** 3
    colour = GOLD if side < 0 else VIOLET
    return tuple(min(1.0, c * (0.25 + 0.5 * hit + 0.4 * spot) + 0.3 * hit * spot) for c in colour)
