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
    low = {"shoulder": -12, "elbow": -20, "nod": -13}
    boom = Flow(
        body=[
            (2.4, low), (3.2, low | {"sway": 2, "throw": 0.5, "side": 1}),
            (5.6, low | {"sway": 5, "side": 0.8}), (7, low | {"sway": 0}), (8, low | {"elbow": -22}),  # still
            (10.6, TALL | {"shoulder": 19, "elbow": 27, "nod": 15}), (11.6, TALL | {"shoulder": 19, "elbow": 27, "nod": 15, "sway": 4, "side": 0.8}),
            (14, {"shoulder": 8, "elbow": 8, "nod": 2, "sway": 6, "side": 1.6, "tilt": 6 * side}),
            (17.4, {}),
        ],
        light=[
            (0, lava(0.0, 0.95, 7), 0.5),
            (8.9, over(burst("white", 1.8, low=0.0, start=16), sparks, burst("orange", 5, low=0.25, start=16)), 0.12),
            (13, lava(0.7, 0.15, 4.5), 1.6),
        ],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = boom.play(robot, "red")
    await boom.at(2.6)
    robot.say("[low, rumbling, building] Grrrrrrrr...")
    await boom.at(8.9)
    robot.say("[explosive] KA-BOOOM!")
    await boom.at(14)
    robot.say("[hissing out] Pssshhh...")
    await going
