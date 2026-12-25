import random

from pai_act.flow import TALL, Flow, burst, fill, glow, over


def arcs(left, colour):
    def paint(beat, pixel):
        return colour if pixel // 11 < left and pixel % 11 < 8 else (0, 0, 0)

    return paint


async def countdown(robot, size=1.0, speed=1.0):
    """Dips on two short beeps, red then amber, and shoots up on a long green start signal."""
    side = random.choice((-1, 1))
    ready = {"turn": -7 * side, "tilt": 9 * side, "shoulder": -13, "elbow": -19, "nod": -15}
    launch = TALL | {"turn": 0, "tilt": 0, "nod": 10}
    # Each cue follows the elbow and head a fifth of a beat after the hips.
    count = Flow(
        body=[
            (1, {"turn": 7 * side, "tilt": -9 * side, "shoulder": -6, "elbow": -10, "nod": -13}),
            (2.4, {"turn": 0, "tilt": 0, "shoulder": 5, "elbow": 9, "nod": 7}),
            (3.8, ready),
            (4.5, ready),
            (6.6, launch),
            (7.5, launch),
            (9.7, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.6, arcs(3, (1, 0.02, 0)), 0.6),
            (2.4, arcs(2, (1, 0.28, 0)), 0.3),
            (3.5, glow("yellow"), 0.5),
            (4.5, arcs(1, (1, 0.78, 0)), 0.2),
            (4.7, glow("off"), 0.15),
            (4.9, fill("green", 1.9, level=1), 0.5),
            (6.5, over(burst((0.24, 1, 0.36), beats=1.6), glow("green")), 0.3),
            (7.8, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.59, 0.63) / speed,
        size=size * random.uniform(0.95, 1.03),
    )
    going = count.play(robot, "green")
    if hasattr(robot, "say"):
        for beat in (1.2, 4):
            await count.at(beat)
            if going.done():
                return
            robot.say("[short, crisp] Bip!")
        await count.at(6.8)
        if going.done():
            return
        if side == 1:
            robot.say("[rising pitch, bright] Beeeep!")
        else:
            robot.say("[rising pitch] Biiiip!")
    await going
