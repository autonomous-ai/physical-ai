# Learned from: https://commons.wikimedia.org/wiki/File:PoolFrogCroacking3.ogv, 0–8 s, Viridiflavus, CC BY-SA 3.0
import math
import random

from pai_act.flow import COIL, TALL, Flow, fill, glow, over, run


async def frog(robot, size=1.0, speed=1.0):
    """Crouches at the waterline, puffs two pale green cheeks, springs up croaking and splashes down."""
    side = random.choice((-1, 1))
    low = COIL | {"turn": -16 * side, "tilt": 9 * side, "nod": -14}
    high = TALL | {"turn": 9 * side, "tilt": -8 * side, "nod": 16}
    land = low | {"turn": 19 * side, "tilt": -12 * side}

    def cheeks(beat, pixel):
        # The frog's eyes stay still as the two white sacs balloon on either side.
        spread = 1 + 6 * math.sin(math.pi * min(1, beat / 2)) ** 2
        pale = math.exp(-(((pixel % 16 - 8) / spread) ** 4))
        return 0.51 * pale, 1, 0.34 * pale

    hop = Flow(
        body=[
            (2, low),
            (2.6, {"nod": -1}),
            (3.5, low),
            (6.6, low),
            (9.7, high),
            (10.3, high),
            (13.4, land),
            (13.7, land),
            (15.7, {}),
        ],
        light=[
            (0, fill("green", 2, back=0.28)),
            (1.9, cheeks, 0.5),
            (3.4, glow("green", 0.21), 0.8),
            (6.6, glow("green"), 3),
            (9, cheeks, 0.45),
            (10.9, glow("green", 0.29), 1.8),
            (13.2, over(glow("green", 0.68), run("cyan", 2, width=14, way=side)), 0.3),
            (14, glow("green", 0.52), 1.7),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size * random.uniform(0.96, 1.04),
    )
    going = hop.play(robot, "green")
    if random.choice((True, False)):
        await hop.at(2.9)
        robot.say("[low, throaty] Brrrup!")
    await hop.at(10)
    robot.say("[playful, rising] Ribbit!")
    await going
