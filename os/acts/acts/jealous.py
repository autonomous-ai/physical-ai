import random

from pai_act.flow import Flow, breathe, burst, glow, halves, over, run


async def jealous(robot, size=1.0, speed=1.0):
    """Glances twice at a rival, glows green, pushes in for attention and turns away with a huff."""
    side = random.choice((-1, 1))
    glare = {"turn": 18 * side, "tilt": 14 * side, "nod": -11, "shoulder": -11, "elbow": -12}
    blush = (glow("green", 0.68), breathe("orange", 0.24, 0.96, 2.6))
    sulk = Flow(
        body=[
            (1.9, glare),
            (3.6, {"turn": 0, "tilt": -5 * side, "nod": 5, "shoulder": 8, "elbow": 9}),
            (5.5, glare),
            (6.5, glare),
            (9.1, {"turn": -4 * side, "tilt": -9 * side, "nod": 12, "shoulder": 21, "elbow": 26}),
            (10.1, {"turn": 5 * side, "tilt": 5 * side, "nod": 1, "shoulder": 14, "elbow": 19}),
            (12.6, {"turn": -20 * side, "tilt": -16 * side, "nod": 16, "shoulder": -19, "elbow": -14}),
            (13.5, {"nod": 12, "elbow": -17}),
            (16, {}),
        ],
        light=[
            (0, run("green", 3.5, width=14, back=0.22, way=side)),
            (3.8, breathe("green", 0.3, 1, 4.4)),
            (6.5, over(burst("yellow", 2.6), run("green", 1.4, width=18, back=0.56)), 0.35),
            (9.3, halves(*blush[::side]), 1.4),
            (12.5, breathe("warm", 0.2, 0.64, 4.2), 2.8),
        ],
        beat=random.uniform(0.45, 0.48) / speed,
        size=size,
    )
    going = sulk.play(robot, "green")
    await sulk.at(1.6)
    robot.say("[skeptical] Hmmm?")
    await sulk.at(10.7)
    if random.choice((True, False)):
        robot.say("[sulky] Hmph!")
    else:
        robot.say("[scoffs] Pfft!")
    await going
