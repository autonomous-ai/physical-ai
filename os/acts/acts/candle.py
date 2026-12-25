import math
import random

from pai_act.flow import Flow, burst, fill, glow, over


async def candle(robot, size=1.0, speed=1.0):
    """A candle catches, leans in a draught, flares upright and bows as the last ember fades."""
    side = random.choice((-1, 1))
    breeze = random.uniform(0.8, 1.2)

    def wick(t, pixel):
        # The hot core bends towards the same side as the shade, almost going out.
        draught = max(0, 1 - abs(t - 6.3) / 2.8)
        tip = side * (7 * draught + 2 * math.sin(4 * t))
        core = ((1 + math.cos((pixel - tip) * math.pi / 16)) / 2) ** 3
        heat = (0.83 + 0.12 * math.sin(6 * t) + 0.05 * math.sin(11 * t * breeze)) * (1 - 0.8 * draught)
        return (heat, heat * (0.12 + 0.62 * core), heat * 0.12 * core)

    bent = {"turn": 16 * side, "tilt": 20 * side, "shoulder": 13, "elbow": 4, "nod": -6}
    flame = Flow(
        body=[
            (1.6, {"turn": -4 * side, "shoulder": -10, "elbow": -14, "nod": 3}),
            (3.8, {"turn": 3 * side, "tilt": -5 * side, "shoulder": 14, "elbow": 25, "nod": -7}),
            (5, {"turn": -6 * side, "tilt": 8 * side, "elbow": 20, "nod": -4}),
            (6, {"turn": 2 * side, "tilt": -4 * side, "elbow": 27, "nod": -8}),
            (7.9, bent), (8.6, bent),
            (10.6, {"turn": -9 * side, "tilt": -12 * side, "shoulder": 17, "elbow": 30, "nod": 7}),
            (11.5, {"turn": 0, "tilt": 0, "nod": 3}),
            (13.6, {"turn": 4 * side, "tilt": 6 * side, "shoulder": 10, "elbow": -8, "nod": -15}),
            (15.4, {}),
        ],
        light=[
            (0, glow("warm", 0.32)), (0.2, glow("red", 0.09), 1.3),
            (1.5, fill("orange", 2), 0.5), (2, wick, 2),
            (9.6, over(burst("white", 2.5, start=16), wick), 0.6),
            (11.6, fill("orange", 1.7, down=True, back=0.02), 0.6),
            (13.7, glow("warm", 0.32), 2),
        ],
        beat=random.uniform(0.44, 0.48) / speed, size=size * random.uniform(0.93, 1),
    )
    going = flame.play(robot, "warm")
    await flame.at(1.5)
    if side > 0:
        robot.say("[whispers] Fsssh.")
    else:
        robot.say("[soft, breathy] Whoosh.")
    await flame.at(11.6)
    if side > 0:
        robot.say("[blows softly] Pffff.")
    else:
        robot.say("[soft exhale] Foooo.")
    await going
