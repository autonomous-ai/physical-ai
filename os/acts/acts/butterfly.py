import math
import random

from pai_act.flow import Flow, glow


def wings(beat, pixel):
    # Two turquoise fans, mirrored across the ring, with a gold leading edge.
    span = 3.5 + 3.5 * (1 - math.cos(beat * math.pi)) / 2
    edge = span - abs(pixel % 16 - 7.5)
    if edge < -0.5:
        return (0.01, 0.02, 0.08)
    if edge < 1.4:
        return (1, 0.77, 0.08)
    return (0, 0.89, 1)


async def butterfly(robot, size=1.0, speed=1.0):
    """Flutters in a wide figure of eight, lands and folds two turquoise wings tipped with gold."""
    side = random.choice((-1, 1))
    # Each loop climbs on the way out, banks at its widest point and swoops back low.
    high = {"shoulder": 13, "elbow": 21, "nod": 5}
    bank = {"shoulder": 8, "elbow": 0, "nod": -5}
    low = {"shoulder": 5, "elbow": -20, "nod": -12}
    perch = {"shoulder": 4, "elbow": -16, "nod": -10, "turn": 0, "tilt": 0}
    flight = Flow(
        body=[
            (1.2, high | {"turn": 13 * side, "tilt": -14 * side}),
            (2.4, bank | {"turn": 21 * side, "tilt": -19 * side}),
            (3.6, low | {"turn": 14 * side, "tilt": -6 * side}),
            (4.8, {"turn": 0, "tilt": 9 * side, "shoulder": 9, "elbow": 0, "nod": 1}),
            (6, high | {"turn": -14 * side, "tilt": 18 * side, "elbow": 25}),
            (7.2, bank | {"turn": -21 * side, "tilt": 19 * side}),
            (8.4, low | {"turn": -14 * side, "tilt": 6 * side}),
            (9.6, {"turn": -3 * side, "tilt": -7 * side, "shoulder": 8, "elbow": -5, "nod": 1}),
            (10.8, perch),
            (11.8, perch | {"tilt": 9 * side, "elbow": -11, "nod": -5}),
            (12.8, perch),
            (14.4, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.2, lambda beat, pixel: wings(beat / 1.2, pixel), 0.6),
            (8.6, lambda beat, pixel: wings(beat / 1.35, pixel), 0.4),
            (13.5, glow("warm", 0.4), 0.9),
        ],
        beat=random.uniform(0.5, 0.525) / speed,
        size=size * random.uniform(0.95, 1.01),
    )
    flying = flight.play(robot, "cyan")
    if hasattr(robot, "say"):
        await flight.at(1.4)
        if flying.done():
            return
        if side == 1:
            robot.say("[airy, light and quick] Flit, flit, flutter!")
        else:
            robot.say("[airy whisper] Flutter, flutter!")
        await flight.at(6.2)
        if flying.done():
            return
        robot.say("[delighted, softly] Wheee!")
    await flying
