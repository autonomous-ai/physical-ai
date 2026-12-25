import random

from pai_act.flow import Flow, breathe, burst, over, run


async def caterpillar(robot, size=1.0, speed=1.0):
    """Inches sideways in green, arching its back behind its chin, then rears up to look around."""
    way = random.choice((-1, 1))
    # Plant the chin, pull the tail under, reach out again a little farther along the leaf.
    reach = {"shoulder": 10, "elbow": -14, "nod": 12, "tilt": -9 * way}
    loop = {"shoulder": -20, "elbow": -27, "nod": -10, "tilt": 8 * way}
    crawl = over(breathe("green", 0.48, 1, 3.6), run("yellow", 3.6, width=11, way=way))
    inch = Flow(
        body=[
            (1.6, reach | {"turn": -20 * way}),
            (3.4, loop | {"turn": -14 * way}),
            (5.2, reach | {"turn": -5 * way}),
            (7, loop | {"turn": 2 * way}),
            (8.8, reach | {"turn": 11 * way}),
            (10.6, loop | {"turn": 19 * way}),
            (11.1, {"nod": -10}),
            (13.5, {"turn": 7 * way, "shoulder": 4, "elbow": 12, "nod": 16, "tilt": -17 * way}),
            (15.7, {}),
        ],
        light=[
            (0, crawl),
            (13, over(burst("yellow", start=16), breathe("green", 0.65, 1)), 0.35),
            (13.8, breathe("warm", 0.36, 0.8), 1.9),
        ],
        beat=random.uniform(0.46, 0.485) / speed,
        size=size,
    )
    going = inch.play(robot, "green")
    await inch.at(2.5)
    if going.done():
        return
    robot.say("[tiny, squeaky] Eep!")
    await inch.at(6.1)
    if going.done():
        return
    robot.say("[tiny, squeaky] Eep!")
    await inch.at(13.3)
    if going.done():
        return
    robot.say("[surprised, rising] Oop?")
    await going
