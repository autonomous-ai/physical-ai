import random

from pai_act.flow import Flow, burst, fill, glow, over


def arcs(left, colour):
    def paint(beat, pixel):
        return colour if pixel // 11 < left and pixel % 11 < 8 else (0, 0, 0)

    return paint


async def countdown(robot, size=1.0, speed=1.0):
    """Nods away three arcs of light, one by one, then springs up on green."""
    side = random.choice((-1, 1))
    ready = {"turn": 0, "tilt": 0, "shoulder": -11, "elbow": -17, "nod": -14}
    count = Flow(
        body=[
            (1, {"turn": 8 * side, "tilt": -12 * side, "shoulder": -5, "elbow": -7, "nod": -12}),
            (2, {"turn": 4 * side, "tilt": -4 * side, "shoulder": 4, "elbow": 6, "nod": 7}),
            (3, {"turn": -8 * side, "tilt": 11 * side, "shoulder": -7, "elbow": -10, "nod": -13}),
            (4, {"turn": -4 * side, "tilt": 5 * side, "shoulder": 5, "elbow": 7, "nod": 8}),
            (5, ready),
            (5.8, ready),
            (7.8, {"shoulder": 16, "elbow": 28, "nod": 12}),
            (8.5, {"shoulder": 14, "elbow": 25, "nod": 10}),
            (10.5, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, arcs(3, (1, 0.05, 0)), 0.4),
            (2.1, arcs(2, (1, 0.32, 0)), 0.3),
            (4.1, arcs(1, (1, 0.73, 0)), 0.3),
            (5.5, glow("off"), 0.3),
            (6, over(burst("green", 3, start=16), fill("green", 1.4)), 0.15),
            (8.6, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.58, 0.62) / speed,
        size=size * random.uniform(0.95, 1.03),
    )
    going = count.play(robot, "green")
    if hasattr(robot, "say"):
        for beat in (0.3, 2.3):
            await count.at(beat)
            if going.done():
                return
            robot.say("[short, crisp] Bip!")
        await count.at(4.3)
        if going.done():
            return
        if side == 1:
            robot.say("[high, bright] Beeeep!")
        else:
            robot.say("[rising pitch] Biiiip!")
    await going
