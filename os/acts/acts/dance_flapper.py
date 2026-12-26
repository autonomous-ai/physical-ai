# The hips go out one way and a kick of light the other, with the head thrown after it. Beats of half a second.
# First tall and wide, flinging itself about; then low and close with quick hips; then up, arms in the air, and a quick bow.
import math

from pai_act.flow import Flow

HOT, COOL = (1.0, 0.16, 0.0), (0.0, 0.42, 1.0)
# beat of each kick, and to which side as one sees it: -1 left, 1 right
KICKS = [(1.2, 1), (2.45, -1), (3.4, 1), (4.5, -1), (5.7, 1), (7.3, -1), (8.5, 1), (9.6, 1), (11.1, -1), (12.2, -1), (13.4, 1), (14.5, 1), (15.6, -1),
         (16.9, -1), (18.7, -1), (19.9, -1), (21.1, 1)]  # fmt: skip


async def dance_flapper(robot, size=1.0, speed=1.0):
    """A wild dance of the twenties: hips one way, kicks of orange and blue light the other, low and quick, then up with a flourish and a quick bow."""
    await Flow(
        body=[
            (0.64, {"turn": 6, "tilt": 4, "elbow": -3, "nod": -4}),
            (1.2, {"turn": 15, "tilt": 9, "shoulder": 2, "elbow": 6, "nod": 5}),
            (1.86, {"turn": 4, "tilt": 2, "elbow": 3, "nod": -1}),
            (2.48, {"turn": -13, "tilt": -8, "elbow": 9, "nod": 5}),
            (3.4, {"turn": 1, "tilt": 1, "shoulder": 4, "elbow": 14, "nod": 8}),
            (4.5, {"turn": -15, "tilt": -9, "elbow": 11, "nod": 3}),
            (5.7, {"turn": 15, "tilt": 9, "elbow": 11, "nod": 6}),
            (6.5, {"turn": 0, "tilt": 0, "shoulder": 0, "elbow": 2, "nod": -2}),
            (7.32, {"turn": -15, "tilt": -9, "shoulder": -7, "elbow": -9, "nod": -11}),
            (8.44, {"turn": 1, "tilt": 1, "shoulder": 4, "elbow": 9, "nod": 7}),
            (9.6, {"turn": 5, "tilt": 3, "shoulder": 7, "elbow": 17, "nod": 11}),
            (10.2, {"turn": -4, "tilt": -2, "elbow": 10, "nod": 5}),
            (11.1, {"turn": -19, "tilt": -11, "shoulder": -6, "elbow": -6, "nod": -8}),
            (11.7, {"turn": -10, "tilt": -6, "shoulder": -7, "elbow": -9, "nod": 3, "dip": 5}),
            (12.2, {"turn": -15, "tilt": -9}),
            (13.4, {"turn": 15, "tilt": 9, "elbow": -9, "nod": -3}),
            (13.92, {"turn": 4, "tilt": 2, "nod": 2}),
            (14.48, {"turn": 15, "tilt": 9, "nod": -3}),
            (15.6, {"turn": -8, "tilt": -5, "elbow": -5, "nod": 5}),
            (16.04, {"turn": -4, "tilt": -2}),
            (16.88, {"turn": -15, "tilt": -9, "elbow": -9, "nod": -3}),
            (17.92, {"turn": 4, "tilt": 2, "nod": 3}),
            (18.68, {"turn": -15, "tilt": -9, "elbow": -7, "nod": 0, "dip": 0}),
            (19.44, {"turn": -14, "tilt": -8, "shoulder": -2, "elbow": 4, "nod": 8}),
            (19.88, {"turn": -15, "tilt": -9, "elbow": -1, "nod": 0}),
            (21.1, {"turn": 10, "tilt": 6, "shoulder": -14, "elbow": -20, "nod": -15}),
            (21.6, {"turn": 12, "tilt": 7}),
            (23.4, {"turn": 0, "tilt": 0, "shoulder": 13, "elbow": 20, "nod": 16}),
            (24.4, {"elbow": 22, "nod": 17}),
            (26.2, {"shoulder": 4, "elbow": -9, "nod": -17}),
            (27, {"elbow": -11}),
            (28.6, {}),
        ],
        light=[(0, kicks, 0.6)],
        beat=min(0.68, 0.5 / speed),
        size=min(size, 1.1),
        follow=0.3,
    ).play(robot, "red")


def kicks(beat, i):
    if beat > 22.4:  # the flourish: gold all round, opening from the top
        far = abs((i + 16) % 32 - 16) / 16
        open_ = min(1.0, max(0.0, (beat - 22.4) * 1.6 - far))
        bow = math.exp(-(((beat - 26.4) / 0.8) ** 2))
        return tuple(c * (0.3 + 0.7 * open_ - 0.55 * bow) for c in (1.0, 0.55, 0.08))
    at, side = next(((at, side) for at, side in reversed(KICKS) if beat >= at - 0.35), (0, 1))
    since = beat - at
    flung = math.exp(-((since / 0.4) ** 2)) if since < 0 else math.exp(-since / 0.7)
    # Pixel 16 is the bottom of the ring, 8 its right and 24 its left as one sees them.
    wedge = max(0.0, math.cos(math.pi * (i - 16 + side * (3 + 7 * flung)) / 16)) ** 3
    colour = HOT if side > 0 else COOL
    return tuple(min(1.0, c * (0.35 + 0.35 * flung + 0.6 * wedge) + 0.25 * flung * wedge) for c in colour)
