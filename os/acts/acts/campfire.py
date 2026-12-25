import math
import random

from pai_act.flow import TALL, Flow, burst, over, twinkle


async def campfire(robot, size=1.0, speed=1.0):
    """Kindles from a single ember, flares and sways in a gust, then dwindles to one glowing coal."""
    wind = random.choice((-1, 1))
    low = {"turn": -5 * wind, "tilt": 7 * wind, "shoulder": -19, "elbow": -24, "nod": 2}
    sparks = twinkle("yellow", low=0, high=0.94, beats=2.7, share=0.17)

    def coal(beat, i):
        heat = (0.75 + 0.2 * math.sin(beat * 3)) * max(0, 1 - abs(i - 16) / 3)
        return 0.04 + heat, 0.19 * heat, 0

    def flames(beat, i):
        # A new tongue of fire climbs each side, one a little ahead of the other.
        height = abs(i - 16) / 16
        phase = beat * 3.7 - height * 5 + (1.6 if i < 16 else 0)
        heat = (1 - 0.47 * height) * (0.77 + 0.23 * math.sin(phase))
        return 0.28 + 0.72 * heat, 0.62 * heat ** 2, 0

    fire = Flow(
        body=[
            (1.9, low),
            (2.6, low),
            (4.4, {"turn": 0, "tilt": 0, "shoulder": -2, "elbow": 0, "nod": 7,
                   "sway": 8 * wind, "throw": 0.8, "side": 1.3}),
            (6.5, TALL | {"nod": -10, "sway": 11 * wind}),
            (8.3, {"shoulder": 16, "elbow": 25, "nod": 4, "sway": 12 * wind}),
            (9.6, TALL | {"nod": -9, "sway": 9 * wind}),
            (12.9, low | {"sway": 0}),
            (15, {}),
        ],
        light=[
            (0, coal),
            (2.2, flames, 1.5),
            (5.9, over(burst("yellow", 3, start=16), flames, sparks), 0.55),
            (7.4, over(flames, sparks), 0.9),
            (10, flames, 1.2),
            (10.6, coal, 3.2),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = fire.play(robot, "orange")
    await fire.at(2.1)
    robot.say("[quiet crackling] Krrr, tik tik.")
    await fire.at(6.4)
    robot.say("[breathy, swelling] Fwoooosh!")
    await fire.at(9.6)
    robot.say("[soft pop] Plip!")
    await going
