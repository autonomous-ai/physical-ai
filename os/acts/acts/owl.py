import math
import random

from pai_act.flow import Flow, glow


def eyes(beat, pixel):
    # Two amber eyes narrow to slits as the head swivels.
    blink = sum(math.exp(-((beat - at) / 0.22) ** 2) for at in (4.1, 8.3, 11.9))
    pupil = math.cos(math.pi * (pixel - 8) / 16) ** 8
    gold = (1 - blink) * (0.06 + 0.94 * pupil)
    return gold, 0.52 * gold, 0.015


async def owl(robot, size=1.0, speed=1.0):
    """Two amber eyes blink as an owl cocks its head, swivels on its perch and hoots."""
    side = random.choice((-1, 1))
    listen = {"shoulder": 7, "elbow": 13, "tilt": 25 * side, "turn": -5 * side, "nod": -4}
    perch = Flow(
        body=[
            (1.6, listen),
            (2.3, listen),
            (4.2, {"turn": 21 * side, "tilt": -12 * side, "elbow": 22, "nod": -8}),
            (5.1, {"shoulder": 4, "elbow": 16, "nod": 2}),
            (7.5, {"turn": -21 * side, "tilt": 14 * side, "elbow": 24, "nod": -7}),
            (8.5, {"turn": -15 * side, "tilt": 23 * side, "elbow": 15, "nod": -1}),
            (10.4, {"turn": 0, "tilt": 0, "shoulder": 14, "elbow": 29, "nod": 8, "dip": 4}),
            (11.6, {"shoulder": 7, "elbow": 17, "nod": -5, "dip": 0}),
            (14, {}),
        ],
        light=[(0, glow("off")), (0.1, eyes, 0.9), (12.2, glow("off"), 1.8)],
        beat=random.uniform(0.45, 0.49) / speed, size=size * random.uniform(0.93, 1.02),
    )
    move = perch.play(robot, "orange")
    await perch.at(2.4)
    robot.say(random.choice(("[curious, soft] Hoo?", "[softly] Hoo-oo?")))
    await perch.at(9.3)
    robot.say("[low, rounded] Hoo-hoo.")
    await move
