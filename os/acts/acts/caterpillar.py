import random

from pai_act.flow import CHIN_UP, COIL, PECK, Flow, breathe, burst, over, run


async def caterpillar(robot, size=1.0, speed=1.0):
    """Inches along a leaf, reaching far out and pulling into a tight green loop twice, then peers up."""
    way = random.choice((-1, 1))
    reach = PECK | {"nod": 13, "tilt": -7 * way}
    loop = COIL | {"nod": -9, "tilt": 10 * way}
    # One trip around the ring for every length of the body.
    leaf = (0.12, 1, 0.04)
    crawl = over(breathe(leaf, 0.16, 0.48, 5), run(leaf, 5, width=14, way=way))
    inch = Flow(
        body=[
            (2.5, reach | {"turn": -19 * way}),
            (5, loop | {"turn": -9 * way}),
            (7.5, reach | {"turn": 7 * way}),
            (10, loop | {"turn": 19 * way}),
            (10.5, {"nod": -9}),
            (13.7, CHIN_UP | {"turn": 4 * way, "tilt": -17 * way}),
            (16.4, {}),
        ],
        light=[
            (0, crawl),
            (10.5, breathe(leaf, 0.32, 0.94, 6), 1.4),
            (13.4, over(burst("yellow", start=16), breathe(leaf, 0.65, 1)), 0.35),
            (14.2, breathe("warm", 0.36, 0.8), 2.2),
        ],
        beat=random.uniform(0.45, 0.47) / speed,
        size=size,
    )
    going = inch.play(robot, "green")
    await inch.at(4.9)
    robot.say("[tiny, squeezing] Squinch!")
    await inch.at(9.9)
    robot.say("[tiny, squeezing] Squinch!")
    await inch.at(13.7)
    robot.say("[surprised, rising] Oop?")
    await going
