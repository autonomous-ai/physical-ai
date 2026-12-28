# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp.
import math
import random

from pai_act.flow import Flow, glow, weave


async def follow_something(robot, size=1.0, speed=1.0):
    """Dips its head and slowly follows something small across the desk, then loses interest: quietly busy by itself."""
    side = random.choice((-1, 1))  # where it comes from

    def toward(beat, pixel):
        """A little more light on the side it looks to, going across with its head."""
        where = side * max(-1, min(1, (beat - 6) / 3))
        light = 0.16 + 0.32 * ((1 + math.cos(math.tau * pixel / 32 + 1.1 * where)) / 2) ** 1.5
        return light, 0.55 * light, 0

    end = 17
    await Flow(
        body=weave(
            end,
            # The nod's motor sticks on a slow start.
            ramps={"nod": 0.2, "tilt": 0.45, "turn": 0.45, "elbow": 0.45},
            nod=[(0.3, 1.7, -14), (10.3, 11.7, 0)],
            tilt=[(0.8, 3, -10 * side), (3.6, 8.4, 12 * side), (12, 14.9, 0)],
            turn=[(1.6, 4.4, -13 * side), (5, 10.8, 14 * side), (12.8, 16.4, 0)],
            elbow=[(2.8, 5.6, -9), (9.9, 13.2, 8), (14, 16.9, 0)],
        ),
        light=[(0, glow("warm", 0.27)), (0.3, toward, 1.4), (11, glow("warm", 0.27), 2.4)],
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size * random.uniform(0.95, 1.05),
        follow=0,
    ).play(robot, "warm")
