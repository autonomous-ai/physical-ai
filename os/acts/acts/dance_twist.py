# Learned from: https://archive.org/details/202479_Home_Movie_004386, 612.75–620.25 s.
# Prelinger Archives, silent home movie. Filmmaker and licence unlisted. Motion study only.
from math import cos, pi, sin

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


def _heels(beat, pixel):
    # Yellow follows the turning base. Pink swings round the other half with the head.
    swing = sin(pi * beat)
    arc = cos(2 * pi * pixel / 32 - swing * pi / 2)
    yellow = min(1, max(0, 0.5 + arc))
    level = 0.65 + 0.35 * swing**2
    return level, level * (0.06 + 0.76 * yellow), level * 0.52 * (1 - yellow)


async def dance_twist(robot, size=1.0, speed=1.0):
    """The twist, a dance winding low and springing tall as pink and yellow trade sides."""
    # The dancer crosses feet twice, winds down through the knees, then
    # turns in profile at 6.7 s. A little lead at the base keeps the arm moving
    # through each change of direction, with the head arriving last.
    left = {"turn": -20, "tilt": 20}
    right = {"turn": 20, "tilt": -20}
    beat = max(0.68, min(1, 0.8 / speed))
    await Flow(
        body=[
            (0.5, {"turn": 9, "tilt": -8, "shoulder": -8, "elbow": -9, "nod": -5}),
            (1.5, left | {"shoulder": 19, "elbow": 24, "nod": 8}),
            (2.5, right | {"shoulder": 7, "elbow": -2, "nod": -3}),
            (3.5, left | {"shoulder": 23, "elbow": 30, "nod": 6}),
            (4.5, right | {"shoulder": 15, "elbow": 5, "nod": -5}),
            (5.5, left | {"shoulder": 6, "elbow": 12, "nod": -11}),
            (6.5, right | {"shoulder": -8, "elbow": -13, "nod": -4}),
            (7.5, left | {"shoulder": -21, "elbow": -30, "nod": 2}),
            # Off the floor at once, and up through the middle: no second circle down there.
            (8.5, right | {"shoulder": -4, "elbow": -9, "nod": 12}),
            (9.5, {"turn": -19, "tilt": 19, "shoulder": 12, "elbow": 13, "nod": 14}),
            (10.5, {"turn": 14, "tilt": -25, "shoulder": 23, "elbow": 30, "nod": 7}),
            (11.8, {}),
        ],
        light=[(0, _heels), (10.75, glow("warm", 0.35), 1.25)],
        beat=beat,
        follow=2 / 3,
        size=min(size, 1.28 * beat),
    ).play(robot)
