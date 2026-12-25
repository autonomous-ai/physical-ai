import random

from pai_act.flow import (
    CHIN_UP,
    COIL,
    LEAN,
    Flow,
    breathe,
    burst,
    fill,
    glow,
    over,
    run,
    twinkle,
)


async def dragon(robot, size=1.0, speed=1.0):
    """A dragon stirs among the embers, draws a huge breath and roars a fan of fire across the table."""
    side = random.choice((-1, 1))
    coiled = COIL | {"turn": 13 * side, "tilt": -15 * side, "nod": -8}
    inhale = CHIN_UP | {"turn": -15 * side, "tilt": 9 * side}
    flame = LEAN | {"turn": -21 * side, "tilt": -13 * side, "elbow": 9, "nod": 3}
    blaze = Flow(
        body=[
            (2.1, coiled),
            (2.7, coiled),
            (5.9, inhale),
            (6.8, inhale),
            (8.6, flame),
            (10.1, {"turn": 2 * side, "tilt": 0, "elbow": 5, "nod": -6, "dip": 4}),
            (11.6, {"turn": 21 * side, "tilt": 13 * side, "elbow": 9, "nod": 6, "dip": 0}),
            (13.2, {"turn": 14 * side, "tilt": 9 * side, "shoulder": -4, "elbow": -12, "nod": -8}),
            (15.2, {}),
        ],
        light=[
            (0, over(breathe("red", 0.12, 0.59, 2.4), twinkle("orange", high=0.5))),
            (2.7, fill("red", 3.3, level=1), 0.6),
            (5.9, run("red", 1.1, width=22, back=0.56, way=-side), 0.35),
            (7.8, burst("orange", 1, start=16), 0.25),
            (8.4, over(glow("red"), twinkle("yellow", 0.25, 1, 0.9, 0.6), run("orange", 1.5, way=side)), 0.2),
            (11.8, fill("orange", 1.4, down=True), 0.5),
            (13, over(glow("red", 0.22), twinkle("orange", high=0.65, share=0.16)), 0.6),
        ],
        beat=random.uniform(0.48, 0.50) / speed,
        size=size * random.uniform(0.94, 1),
    )
    move = blaze.play(robot, "red")
    await blaze.at(2.8)
    if hasattr(robot, "say"):
        robot.say("[deep rumbling growl] Grrrr...")
    await blaze.at(8.6)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[dragon roaring] Raaawrrr!")
        else:
            robot.say("[growling, fierce] Graaah!")
    await move
