import math
import random

from pai_act.flow import Flow, glow


def wings(beat, pixel):
    # Mirror the two wings. A bright edge travels out from the body and folds back in.
    spread = (1 - math.cos(math.pi * beat)) / 2
    distance = abs(pixel % 16 - 8)
    edge = 1 + 6 * spread - distance
    if edge < 0:
        return (0.01, 0.03, 0.07)
    if edge < 1:
        return (1, 0.8, 0.16)
    return (0.02, 0.6 + 0.38 * spread, 1)


async def butterfly(robot, size=1.0, speed=1.0):
    """Opens two blue wings, flutters up, drifts across and folds its wings on landing."""
    side = random.choice((-1, 1))
    poised = {"turn": 11 * side, "tilt": -8 * side, "shoulder": -4, "elbow": -8, "nod": 4}
    hover = {"shoulder": 15, "elbow": 24, "nod": 6, "turn": -12 * side, "tilt": 18 * side}
    flight = Flow(
        body=[
            (1.3, poised),
            (1.9, poised),
            (3, {"turn": 15 * side, "tilt": -17 * side, "shoulder": 6, "elbow": 9, "nod": 8}),
            (4, {"turn": 7 * side, "tilt": 7 * side, "shoulder": 2, "elbow": 2, "nod": -2}),
            (5, {"turn": 2 * side, "tilt": -8 * side, "shoulder": 12, "elbow": 19, "nod": 6}),
            (6, {"turn": -6 * side, "tilt": 6 * side, "shoulder": 7, "elbow": 11, "nod": -2}),
            (7, hover),
            (8.3, {"turn": -18 * side, "tilt": 14 * side, "shoulder": 14, "elbow": 21, "nod": -2}),
            (9.5, {"turn": -8 * side, "tilt": -8 * side, "shoulder": 8, "elbow": 10, "nod": -6}),
            (11, {"turn": 5 * side, "tilt": 6 * side, "shoulder": 3, "elbow": -12, "nod": -10}),
            (12.2, {"turn": 2 * side, "tilt": -4 * side, "shoulder": 1, "elbow": -13, "nod": -7}),
            (13.6, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.2, wings, 0.6),
            (7.2, lambda beat, pixel: wings(1, pixel), 0.25),
            (8.2, wings, 0.7),
            (11.3, lambda beat, pixel: wings(0, pixel), 0.9),
            (12.3, glow("warm", 0.4), 1.4),
        ],
        beat=max(0.42, random.uniform(0.49, 0.53) / speed),
        size=size * random.uniform(0.95, 1.03),
    )
    flying = flight.play(robot, "cyan")
    if hasattr(robot, "say"):
        await flight.at(3.2)
        if flying.done():
            return
        if side == 1:
            robot.say("[whispers, quick and light] Flit, flit!")
        else:
            robot.say("[airy whisper] Flutter, flutter!")
        await flight.at(7.2)
        if flying.done():
            return
        robot.say("[delighted, softly] Wheee!")
    await flying
