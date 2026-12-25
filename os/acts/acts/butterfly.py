import math
import random

from pai_act.flow import Flow, burst, glow, over, twinkle


def wings(beat, pixel):
    # Four wings unfold from their roots, leaving purple between them.
    span = 2.2 - 1.6 * math.cos(math.pi * beat)
    edge = min(1, max(0, span + 0.5 - abs(pixel % 8 - 3.5)))
    return (0.13 + 0.87 * edge, 0.26 * edge, 0.48 + 0.29 * edge)


async def butterfly(robot, size=1.0, speed=1.0):
    """Flutters up in a zigzag, pink wings opening and closing, then dips to land."""
    side = random.choice((-1, 1))
    poised = {"turn": 13 * side, "tilt": -10 * side, "elbow": 4, "shoulder": 2, "nod": -5}
    flight = Flow(
        body=[
            (1.2, {"turn": -8 * side, "tilt": 13 * side, "shoulder": -8, "elbow": -12, "nod": -6}),
            (2.7, {"turn": 6 * side, "tilt": -13 * side, "shoulder": 6, "elbow": 13, "nod": 6}),
            (3.7, {"turn": 12 * side, "tilt": 3 * side, "shoulder": 0, "elbow": 2, "nod": -7}),
            (4.8, {"turn": 16 * side, "tilt": -15 * side, "shoulder": 8, "elbow": 16, "nod": 2}),
            (5.9, poised),
            (6.5, poised),
            (8, {"turn": -14 * side, "tilt": 17 * side, "shoulder": 16, "elbow": 28, "nod": 8}),
            (9.2, {"turn": -17 * side, "tilt": -3 * side, "shoulder": 7, "elbow": 13, "nod": -3}),
            (10.3, {"turn": -8 * side, "tilt": 12 * side, "shoulder": 3, "elbow": 6, "nod": 4}),
            (11.5, {"turn": 3 * side, "tilt": -6 * side, "shoulder": -6, "elbow": -10, "nod": -9}),
            (13, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, wings, 0.9),
            (7.5, over(wings, burst("yellow", 1.3)), 0.4),
            (9, wings, 0.6),
            (10.8, twinkle("pink", beats=2), 0.9),
            (11.6, glow("warm", 0.4), 1.5),
        ],
        beat=max(0.42, random.uniform(0.51, 0.55) / speed),
        size=size * random.uniform(0.94, 1.03),
    )
    flying = flight.play(robot, "pink")
    if hasattr(robot, "say"):
        await flight.at(1.3)
        if flying.done():
            return
        if side == 1:
            robot.say("[whispers, airy] Frrr... frrr!")
        else:
            robot.say("[soft, playful] Prrr... prrr!")
        await flight.at(6.6)
        if flying.done():
            return
        robot.say("[breathy, rising] Fwooo!")
    await flying
