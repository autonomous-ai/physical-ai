import random

from pai_act.flow import Flow, breathe, burst, glow, over, run


async def jealous(robot, size=1.0, speed=1.0):
    """Steals two jealous looks, tosses its head away with a green flash and a huff, then sneaks a look back."""
    side = random.uniform(0.90, 1.0)
    rival = {"turn": 17 * side, "tilt": 10 * side, "nod": -3, "shoulder": 10, "elbow": 10}
    stare = rival | {"tilt": 16 * side, "nod": -9}
    snub = {"turn": -21 * side, "tilt": -19 * side, "nod": 17, "shoulder": -12, "elbow": -3}
    sulk = Flow(
        body=[
            (1.8, rival),
            (3.3, {"turn": -4 * side, "tilt": -7 * side, "nod": 4, "shoulder": 1, "elbow": 4}),
            (5, stare),
            (6.1, stare),
            (7, {"turn": 6 * side, "tilt": 9 * side, "nod": -7, "shoulder": 3, "elbow": 1}),
            (8.4, snub),
            (10.6, snub),
            (12.5, {"turn": 4 * side, "tilt": 10 * side, "nod": -5, "shoulder": -7, "elbow": -12}),
            (13.4, {"turn": -7 * side, "tilt": -2 * side, "nod": 0}),
            (15.5, {}),
        ],
        light=[
            (0, run("green", 3.4, width=10, back=0.2, way=1)),
            (4, breathe("green", 0.09, 0.5, 2.8)),
            (7.6, over(burst("green", 2, low=0.22), glow("green", 0.35)), 0.25),
            (10.5, run("green", 2.5, width=8, back=0.16, way=-1)),
            (13.2, glow("warm", 0.4), 2.3),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size,
    )
    going = sulk.play(robot, "green")
    await sulk.at(1.8)
    robot.say("[skeptical] Hmmm?")
    await sulk.at(7.9)
    if random.choice((True, False)):
        robot.say("[sulky] Hmph!")
    else:
        robot.say("[scoffs] Pfft!")
    await going
