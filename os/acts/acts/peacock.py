import math
import random

from pai_act.flow import Flow, breathe, burst, over


async def peacock(robot, size=1.0, speed=1.0):
    """Struts tall, showing off a fan of blue, green and gold that opens around its face and folds away."""
    side = random.choice((-1, 1))
    folded = {"turn": -10 * side, "shoulder": -13, "elbow": -17, "tilt": 9 * side, "nod": -10}
    parade = Flow(
        body=[
            (1.8, folded),
            (2.5, folded),
            (5, {"turn": 12 * side, "shoulder": 19, "elbow": 29, "tilt": 8 * side, "nod": 13}),
            (6, {"turn": 13 * side, "sway": 4, "dip": 5, "side": 1.4}),
            (7.5, {"turn": 0, "shoulder": 12, "elbow": 18, "tilt": 0, "nod": -5}),
            (9, {"turn": -13 * side, "shoulder": 18, "elbow": 28, "tilt": -9 * side, "nod": 11}),
            (10, {"turn": -14 * side, "sway": 0, "dip": 0}),
            (12.5, {"turn": 3 * side, "shoulder": -6, "elbow": -9, "tilt": -3 * side, "nod": -8}),
            (14, {}),
        ],
        light=[
            (0, breathe("blue", 0.06, 0.38)),
            (2.3, over(feathers(side), burst("cyan", 2, low=0, start=16)), 0.4),
            (12, breathe("warm", 0.15, 0.34), 2),
        ],
        beat=random.uniform(0.46, 0.50) / speed,
        size=size * random.uniform(0.94, 1.05),
    )
    move = parade.play(robot, "cyan")
    await parade.at(4.2)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[playful, high bird call] Kee-yow!")
        else:
            robot.say("[proud, trilling] Prrr-ow!")
    await move


def feathers(side):
    # Each blue eye has a gold rim. A glint travels across the open fan.
    plume = [
        (0, 0.8, 0.3),
        (0, 1, 0.9),
        (1, 0.56, 0),
        (0, 0.18, 1),
        (0, 0, 0.65),
        (1, 0.56, 0),
        (0, 1, 0.9),
        (0, 0.8, 0.3),
    ]

    def paint(beat, pixel):
        width = 16 * min(1, beat / 2.7, max(0, (10.5 - beat) / 3))
        spread = min(1, max(0, width - abs(pixel - 15.5) + 0.5))
        sheen = 0.75 + 0.25 * math.cos(math.tau * (beat / 3 - side * pixel / 24))
        return tuple(channel * spread * sheen for channel in plume[pixel % 8])

    return paint
