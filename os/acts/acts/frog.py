import random

from pai_act.flow import COIL, TALL, Flow, breathe, burst, fill, glow, over, run


async def frog(robot, size=1.0, speed=1.0):
    """Squashes down, puffs its green throat, springs up with a croak and lands in a deep squat."""
    side = random.choice((-1, 1))
    low = COIL | {"turn": -14 * side, "tilt": 10 * side, "nod": -9}
    land = COIL | {"turn": 18 * side, "tilt": -12 * side, "nod": -7}
    hop = Flow(
        body=[
            (2.2, low),
            (3.1, low | {"nod": 10}),
            (4, low),
            (5, low),
            (8, TALL | {"turn": 10 * side, "tilt": -7 * side, "nod": 14}),
            (8.6, {"nod": 8}),
            (11.8, land),
            (12.9, land),
            (15.4, {}),
        ],
        light=[
            (0, fill("green", 2, back=0.25)),
            (2.1, breathe("green", 0.17, 1, beats=2), 0.45),
            (4, glow("green", 0.14)),
            (5.6, fill("green", 2.4), 0.45),
            (7.8, over(glow("green"), burst((0.38, 1, 0.22), 1.4, start=16)), 0.3),
            (9.6, glow("green", 0.5)),
            (11.5, over(burst("cyan"), run("green", 1.7, width=16, way=side)), 0.35),
            (13.1, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size * random.uniform(0.94, 1.04),
    )
    going = hop.play(robot, "green")
    if random.choice((True, False)):
        await hop.at(3.1)
        robot.say("[low, throaty] Brrrup!")
    await hop.at(8)
    robot.say("[playful, rising] Ribbit!")
    await going
