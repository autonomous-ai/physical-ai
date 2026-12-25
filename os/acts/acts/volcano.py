import math
import random

from pai_act.flow import PIXELS, TALL, Flow, burst, over


def lava(low, high, beats):
    """Rises from the bottom of the ring, seething, from deep red to orange."""

    def paint(beat, i):
        height = (1 + math.cos(2 * math.pi * i / PIXELS)) / 2
        full = low + (high - low) * min(1.0, beat / beats) + 0.06 * math.sin(i * 1.9 + beat * 2.4)
        k = max(0.0, min(1.0, (full - height) / 0.18))
        return (0.95 * k + 0.02, 0.22 * k * k * (1 - 0.6 * height), 0.0)

    return paint


def sparks(beat, i):
    """Gold and red thrown out all round, dying away."""
    k = max(0.0, math.sin(i * 2.4 + beat * 5.0)) ** 3 * math.exp(-beat / 3)
    return (1.0 * k, 0.55 * k, 0.05 * k)


async def volcano(robot, size=1.0, speed=1.0):
    """Sits low and grumbles while red lava climbs its ring, trembles, stands dead still, and erupts to its full height in gold and white."""
    side = random.choice((-1, 1))
    low = {"shoulder": -18, "elbow": -24, "nod": -14}
    boom = Flow(
        body=[
            (2.4, low), (3.2, low | {"sway": 2, "throw": 0.5, "side": 1}),
            (5.6, low | {"sway": 5, "side": 0.8}), (7, low | {"sway": 0}), (8, low | {"elbow": -25}),  # still
            (10.5, TALL | {"shoulder": 19, "elbow": 27, "nod": 15}), (12.2, TALL | {"shoulder": 19, "elbow": 27, "nod": 15, "sway": 4, "side": 0.8}),
            (14.6, {"shoulder": 8, "elbow": 8, "nod": 2, "sway": 6, "side": 1.6, "tilt": 6 * side}),
            (17.6, {}),
        ],
        light=[
            (0, lava(0.0, 0.95, 7), 0.5),
            (9.5, over(burst("white", 2.4, low=0.0, start=16), sparks, burst("orange", 6, low=0.3, start=16)), 0.12),
            (13.2, lava(1.1, 0.1, 4), 1.2),
        ],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = boom.play(robot, "red")
    await boom.at(2.6)
    robot.say("[low, rumbling, building] Grrrrrrrr...")
    await boom.at(9.5)
    robot.say("[explosive] KA-BOOOM!")
    await boom.at(14.2)
    robot.say("[hissing out] Pssshhh...")
    await going
