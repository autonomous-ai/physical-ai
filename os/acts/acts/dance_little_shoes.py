# The ring's two lights are the shoes, the lamp is whoever makes them dance: its head goes with every kick and
# stays dead serious. Beats of 0.55 s. The kicks come first, small; the split and the two bows are the big moment.
import math

from pai_act.flow import Flow

GOLD, ROSE = (1.0, 0.5, 0.04), (1.0, 0.05, 0.3)  # the right shoe, the left one
# beat, and how high each shoe is: 0 on the table, 1 beside the face
RIGHT = [(0.4, 0), (1, 0.45), (1.6, 0), (2.7, 0), (3.1, 0.65), (3.5, 0), (3.7, 0), (4, 0.4), (4.3, 0), (4.6, 0.4), (4.85, 0), (5.1, 0.4),
         (5.4, 0), (5.8, 0), (6.2, 1), (6.7, 0), (9.2, 0), (9.6, 0.35), (10.2, 0), (10.8, 0), (11.15, 1), (11.5, 0), (16.6, 0),
         (17.1, 0.6), (20.4, 0.6), (21.1, 0)]  # fmt: skip
LEFT = [(1.6, 0), (2, 0.65), (2.45, 0), (6.8, 0), (7.05, 0.45), (7.35, 0), (7.65, 0.45), (7.95, 0), (8.4, 1), (8.9, 0), (9.2, 0), (9.6, 0.35),
        (10.2, 0), (11.2, 0), (11.6, 1), (12, 0), (16.6, 0), (17.1, 0.6), (20.4, 0.6), (21.1, 0)]  # fmt: skip

# whose colour the ring has: 0 the right shoe's, 1 the left one's
WHOSE = [(1.6, 0), (1.8, 1), (2.7, 1), (2.9, 0), (6.7, 0), (6.9, 1), (9.2, 1), (9.4, 0), (11.3, 0), (11.45, 1), (12.5, 1), (12.7, 0), (13.6, 0),
         (13.9, 1), (15.2, 1), (15.5, 0), (19.3, 0), (19.6, 1), (21, 1), (22, 0)]  # fmt: skip


async def dance_little_shoes(robot, size=1.0, speed=1.0):
    """Makes two little shoes of light dance on the table with a straight face: kicks, a split, and a bow to each side."""
    await Flow(
        body=[
            (0.4, {"turn": 4, "tilt": 2, "elbow": 8, "nod": 5}),
            (1.05, {"turn": -12, "tilt": -8, "elbow": 2, "nod": -4}),
            (1.5, {"turn": 0, "tilt": 2, "elbow": 8, "nod": 2}),
            (2, {"turn": 7, "tilt": 12, "elbow": 10, "nod": 4}),
            (2.5, {"turn": -3, "tilt": 0, "elbow": 5, "nod": 1}),
            (3, {"turn": -11, "tilt": -10, "elbow": 11, "nod": 5}),
            (3.5, {"turn": -3, "tilt": -2, "elbow": 3, "nod": -4}),
            (4, {"turn": -7, "tilt": -6, "elbow": 11, "nod": 4}),
            (4.3, {"elbow": 4, "nod": -4}),
            (4.6, {"elbow": 11, "nod": 4}),
            (4.85, {"elbow": 5, "nod": -3}),
            (5.1, {"elbow": 11, "nod": 4}),
            (5.6, {"turn": -5, "tilt": -4, "elbow": 9, "nod": 3}),
            (6.15, {"turn": -10, "tilt": -11, "elbow": -2, "nod": -10}),
            (6.75, {"turn": 6, "tilt": 8, "elbow": 9, "nod": 4}),
            (7.05, {"turn": 8, "tilt": 13, "elbow": 6, "nod": -2}),
            (7.35, {"turn": 6, "tilt": 12, "elbow": 8, "nod": 2}),
            (7.65, {"turn": 5, "tilt": 14, "elbow": 3, "nod": -3}),
            (7.95, {"turn": 4, "tilt": 12, "elbow": -2, "nod": -5}),
            (8.4, {"turn": -3, "tilt": 9, "elbow": 5, "nod": 3}),
            (8.9, {"turn": -9, "tilt": 0, "elbow": 4, "nod": 6}),
            (9.6, {"turn": -5, "shoulder": -10, "elbow": -9, "nod": -10}),
            (9.9, {"turn": -4, "shoulder": -10, "elbow": -9, "nod": -8}),
            (11.1, {"turn": -5, "tilt": -4, "shoulder": 8, "elbow": 14, "nod": 10}),
            (11.75, {"turn": -6, "tilt": 6, "shoulder": 5, "elbow": 5, "nod": -5}),
            (12.9, {"turn": -17, "tilt": -16, "shoulder": 11, "elbow": 21, "nod": 8}),
            (13.4, {"turn": -16, "tilt": -16}),
            (14.5, {"turn": 14, "tilt": 9, "shoulder": 8, "elbow": 14, "nod": 3, "dip": 4}),
            (15.4, {"turn": 11, "tilt": 6, "sway": 5, "dip": 5}),
            (16.6, {"turn": -3, "tilt": 0, "shoulder": 3, "elbow": 11, "nod": 5, "dip": 0, "sway": 0}),
            (17.3, {"turn": -4, "shoulder": -8, "elbow": -6, "nod": -5}),
            (17.9, {"turn": -6, "shoulder": -8, "elbow": -8, "nod": 3}),
            (18.75, {"turn": -15, "tilt": -12, "shoulder": -8, "elbow": -26, "nod": -17}),
            (18.9, {"turn": -15, "tilt": -12}),
            (19.4, {"turn": 1, "tilt": 0, "elbow": -20, "nod": -9}),
            (20, {"turn": 15, "tilt": 12, "shoulder": -8, "elbow": -26, "nod": -17}),
            (20.15, {"turn": 15, "tilt": 12}),
            (20.9, {"turn": 0, "tilt": 0, "elbow": -7, "nod": 1}),
            (21.4, {"turn": -3, "shoulder": 4, "elbow": 4, "nod": -3}),
            (22.4, {"turn": 1, "tilt": 3, "shoulder": 15, "elbow": 27, "nod": 9}),
            (22.7, {"turn": 3, "tilt": 5}),
            (24, {"turn": 9, "tilt": 6, "shoulder": 0, "elbow": -2, "nod": -17}),
            (25, {"turn": 9, "tilt": 6}),
            (25.9, {"turn": 0, "tilt": 0, "shoulder": 3, "elbow": 9, "nod": 3}),
            (27, {}),
        ],
        light=[(0, shoes, 0.8)],
        beat=min(0.72, 0.55 / speed),
        size=min(size, 1.1),
        follow=0.35,
    ).play(robot)


def shoes(beat, i):
    right, left = height(RIGHT, beat), height(LEFT, beat)
    # The ring takes the colour of the shoe that kicked last; in the split and the bows each has its half.
    rose = height(WHOSE, beat) if beat < 16.6 or beat > 18.2 else (1 if i > 16 else 0)
    ring = [a + (b - a) * rose for a, b in zip(GOLD, ROSE)]
    # Proud after the bows, dim in the last small one, and one wink as it comes up.
    pride = 0.7 * near(beat, 22.6, 0.7) + 0.7 * near(beat, 26, 0.45) - 0.2 * near(beat, 24.5, 0.8)
    base = 0.32 + pride + 0.55 * max(right, left)
    # Pixel 16 is the bottom of the ring, 8 its right and 24 its left as one sees them.
    one, other = shoe(i, 14 - 9 * right), shoe(i, 18 + 9 * left)
    return tuple(min(1.0, c * base + g * one + r * other) for c, g, r in zip(ring, GOLD, ROSE))


def near(beat, at, wide):
    return math.exp(-(((beat - at) / wide) ** 2))


def shoe(i, at):
    return max(0.0, 1 - ((i - at) / 2.4) ** 2)


def height(way, beat):
    if beat <= way[0][0]:
        return way[0][1]
    for (a, low), (b, high) in zip(way, way[1:]):
        if beat < b:
            return low + (high - low) * (1 - math.cos(math.pi * (beat - a) / (b - a))) / 2
    return way[-1][1]
