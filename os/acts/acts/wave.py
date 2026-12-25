import random

from pai_act.flow import Flow, breathe, burst, over, run


async def wave(robot, size=1.0, speed=1.0):
    """Springs up with a bright call and waves in wide turquoise arcs that dwindle to a little wrist flick."""
    side = random.choice((-1, 1))
    ready = {"turn": -11 * side, "tilt": 8 * side, "shoulder": -10, "elbow": -15, "nod": -8}
    hello = Flow(
        body=[
            (1.6, ready),
            (2.3, ready),
            (5.3, {"turn": 18 * side, "tilt": 14 * side, "shoulder": 20, "elbow": 29, "nod": 7}),
            (7, {"turn": -18 * side, "tilt": -14 * side, "shoulder": 13, "elbow": 21, "nod": 2}),
            (8.6, {"turn": 16 * side, "tilt": 14 * side, "shoulder": 18, "elbow": 26, "nod": 7}),
            (10, {"turn": -12 * side, "tilt": -11 * side, "shoulder": 12, "elbow": 17, "nod": 3}),
            (11.3, {"turn": 6 * side, "tilt": 10 * side, "shoulder": 9, "elbow": 12, "nod": 0}),
            (13.5, {}),
        ],
        light=[
            (0, breathe("blue", 0.25, 0.65, 2.3)),
            (2.3, run("cyan", 2.8, width=16, way=side), 0.65),
            (4.7, over(burst("white", 2), run("cyan", 1.65, width=18, back=0.42, way=side)), 0.55),
            (7, run("cyan", 1.55, width=22, back=0.45, way=-side), 0.75),
            (10, breathe("warm", 0.32, 0.9, 3.6), 1.8),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = hello.play(robot, "cyan")
    await hello.at(3.5)
    if random.choice((True, False)):
        robot.say("[bright, playful] Yoo-hoo!")
    else:
        robot.say("[cheery] Hey, hey!")
    await going
