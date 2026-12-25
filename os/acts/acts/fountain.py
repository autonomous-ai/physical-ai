import random

from pai_act.flow import CHIN_UP, COIL, Flow, burst, fill, glow, over, twinkle


async def fountain(robot, size=1.0, speed=1.0):
    """Two jets of water rise from a blue pool, the second soaring overhead and raining down in silver drops."""
    side = random.choice((-1, 1))
    pool = COIL | {"nod": -7, "turn": -6 * side, "tilt": 8 * side}
    spray = over(burst("white", 2.4), twinkle("cyan", low=0.32, beats=1.6))
    water = Flow(
        body=[
            (1.6, {"shoulder": -19, "elbow": -21, "nod": -6}),
            (3.7, {"shoulder": 9, "elbow": 16, "nod": 13, "turn": 9 * side, "tilt": -12 * side}),
            (6.2, pool), (7, pool),
            (10.2, CHIN_UP | {"turn": 0, "tilt": 0}),
            (11, {"nod": 15, "tilt": 7 * side}),
            (14.4, pool), (16.6, {}),
        ],
        light=[
            (0, glow("blue", 0.32)),
            (1.5, fill("cyan", 2, back=0.2), 0.4), (3.5, spray, 0.3),
            (4.2, fill("blue", 2, down=True, back=0.24), 0.8),
            (7, fill("cyan", 3, back=0.2), 0.5), (10, spray, 0.3),
            (11.3, over(fill("blue", 3, down=True, back=0.24), twinkle("white", beats=1.3)), 0.7),
            (14.4, glow("blue", 0.3), 2.2),
        ],
        beat=random.uniform(0.435, 0.455) / speed, size=size * random.uniform(0.94, 1),
    )
    going = water.play(robot, "cyan")
    await water.at(3.8)
    robot.say("[bubbling, playful] Shplish!")
    await water.at(10.3)
    if side > 0:
        robot.say("[big splash, delighted] Shplaaaash!")
    else:
        robot.say("[water spraying, airy] Fwoooosh!")
    await water.at(14.4)
    robot.say("[soft water drops] Plip, plip.")
    await going
