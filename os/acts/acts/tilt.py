# Learned from a silent cartoon of 1925, public domain, picture by picture: somebody puzzles over a thing.
# Thinks, ducks, pops up, and then the head goes over to one side, and to the other. Times are seconds.
import math
import random

from pai_act.flow import Flow, glow


async def tilt(robot, size=1.0, speed=1.0):
    """Ponders, ducks, finds something, and looks at the one spot with its head on one side, from up high, and with its head on the other: curious, what is that?"""
    side = random.choice((-1, 1))

    def arm(high, near):
        return {"shoulder": 10 * high + near, "elbow": 26 * high, "nod": max(-8, min(17, 9 + 8 * high))}

    def away(far, high, near=0):
        """Looking so far to one side, so high (-1 to 1), so many degrees nearer."""
        return arm(high, near) | {"turn": 8 * far * side, "tilt": 18 * far * side}

    def cock(over, high, near=0, nod=3):
        """The head laid over (1 to one side, -1 to the other), the base against it: the face stays on the spot."""
        return arm(high, near) | {"nod": nod, "turn": -14 * over * side, "tilt": 27 * over * side}

    # Light on the side the head leans to, so that the ring lies over too.
    def brow(way):
        def paint(beat, pixel):
            light = 0.25 + 0.75 * max(0, math.cos(math.tau * pixel / 32 + 0.8 * way * side))
            return light, 0.62 * light, 0.2 * light

        return paint

    await Flow(
        body=[
            (0.45, away(1.1, 0.25)),  # aside, thinking
            (0.95, away(0.6, 0.6)),
            (1.5, away(1.25, 0.25)),
            (2.35, away(0.45, -0.85, -7)),  # ducks
            (3.05, away(0.35, 0.2, 7)),  # and pops up: there is something
            (3.65, away(1.0, -0.05, 12)),
            (4.3, cock(-0.8, 0.0, 11)),  # over it, the head on one side: what is that?
            (4.65, cock(-0.75, 0.1, 10)),
            (5.15, cock(-1.12, -0.5, 18)),  # nearer
            (5.6, cock(-1.0, -0.3, 14)),
            (6.0, cock(-1.12, -0.55, 18)),
            (7.0, cock(-0.35, 1.05, -2, 8)),  # back, to see it from up there
            (7.4, cock(-0.5, 0.9, 0, 6)),
            (8.2, cock(0.8, 0.0, 11)),  # and the same spot with the head on the other side
            (8.55, cock(0.75, 0.1, 10)),
            (9.05, cock(1.1, -0.5, 18)),  # nearer
            (9.45, cock(0.95, -0.3, 14)),
            (10.4, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.3, glow("warm", 0.65), 0.4),
            (2.6, glow("warm", 0.9), 0.3),
            (4.0, brow(-1), 0.3),
            (6.3, glow("warm", 0.8), 0.4),
            (7.6, brow(1), 0.4),
            (9.6, glow("warm", 0.45), 0.7),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot)
