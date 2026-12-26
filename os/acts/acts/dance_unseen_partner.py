# The partner is the warm light in the ring: it swings out to one side and round to the other, and the head goes
# after it. Beats of 0.65 s. Slow all through; the big moment is low down, when the partner swings from side to side.
import math

from pai_act.flow import Flow

CANDLE = (1.0, 0.52, 0.1)
# beat, and the colour of the room round the partner: night, dusk, and rose where they are close
ROOM = [(0, (0.02, 0.12, 0.7)), (3, (0.3, 0.04, 0.75)), (5.3, (0.95, 0.05, 0.3)), (7.4, (1.0, 0.24, 0.05)), (10.4, (0.35, 0.04, 0.75)),
        (12.4, (1.0, 0.06, 0.32)), (14.2, (1.0, 0.1, 0.25)), (15.8, (1.0, 0.5, 0.06))]  # fmt: skip
# beat, and where the partner is: -1 out to the left as one sees it, 1 out to the right
PARTNER = [(0, 0), (1.2, 0.5), (2.8, 0.4), (3.6, 0.7), (5.4, -1), (7.4, 1), (10.4, -0.6), (12.1, -0.1), (13.4, 0)]


async def dance_unseen_partner(robot, size=1.0, speed=1.0):
    """Dances slowly with a partner nobody sees: leads them out, sinks low as they swing round, rises, leans over them and holds."""
    await Flow(
        body=[
            (0.4, {"turn": 3, "elbow": 5, "nod": 3}),
            (1.3, {"turn": -9, "tilt": -8, "shoulder": 1, "elbow": 0, "nod": -5}),
            (3, {"turn": -9, "tilt": -5, "shoulder": 12, "elbow": 21, "nod": 11}),
            (3.6, {"turn": -13, "tilt": -13, "shoulder": 7, "elbow": 13, "nod": 4}),
            (4.4, {"turn": 4, "tilt": 2, "shoulder": -6, "elbow": -9, "nod": -5}),
            (5.3, {"turn": 21, "tilt": 18, "shoulder": -16, "elbow": -25, "nod": 2}),
            (6.2, {"turn": 0, "tilt": 0, "elbow": -28, "nod": -10}),
            (7.2, {"turn": -21, "tilt": -18, "elbow": -26, "nod": 1}),
            (7.6, {"turn": -20, "tilt": -18, "nod": 3}),
            (9.1, {"turn": 0, "tilt": 0, "shoulder": -13, "elbow": -23, "nod": -7}),
            (10.4, {"turn": 13, "tilt": 12, "shoulder": 5, "elbow": 6, "nod": 6}),
            (11, {"turn": 9, "tilt": 9, "shoulder": 14, "elbow": 20, "nod": 9}),
            (12.4, {"turn": 5, "tilt": 12, "shoulder": 15, "elbow": -3, "nod": -14}),
            (14, {"turn": 1, "tilt": 15, "shoulder": 16, "elbow": -9, "nod": -17}),
            (15.6, {"turn": 0, "tilt": 0, "shoulder": 5, "elbow": 6, "nod": 4}),
            (16.6, {}),
        ],
        light=[(0, partner, 1.5)],
        beat=min(1.2, 0.65 / speed),
        size=min(size, 1.1),
        follow=0.6,
    ).play(robot, "blue")


def partner(beat, i):
    side = between(PARTNER, beat)
    close = 0.5 * math.exp(-(((beat - 12.5) / 0.7) ** 2)) - 0.38 * math.exp(-(((beat - 14.3) / 0.8) ** 2)) + 0.3 * math.exp(-(((beat - 15.9) / 0.5) ** 2))
    # Pixel 16 is the bottom of the ring, 8 its right and 24 its left as one sees them.
    # Rose floods the ring as it leans over them, then sinks until only the partner glows.
    light = max(0.0, math.cos(math.pi * (i - 16 + 9 * side) / 16)) ** 4
    return tuple(min(1.0, room * (0.45 + close) * (1 - light) + candle * light) for room, candle in zip(room_at(beat), CANDLE))


def room_at(beat):
    return [between([(at, colour[c]) for at, colour in ROOM], beat) for c in range(3)]


def between(way, beat):
    for (a, low), (b, high) in zip(way, way[1:]):
        if beat < b:
            return low + (high - low) * (1 - math.cos(math.pi * (beat - a) / (b - a))) / 2
    return way[-1][1]
