import random

from pai_act.flow import Flow, breathe, burst, glow, over, run


async def ballerina(robot, size=1.0, speed=1.0):
    """Rises onto tiptoe, turns under a pink and white ribbon, balances and sinks into a curtsy."""
    side = random.choice((-1, 1))
    plie = {"turn": -12 * side, "tilt": -8 * side, "shoulder": -12, "elbow": -16, "nod": -6}
    high = {"turn": 15 * side, "tilt": 13 * side, "shoulder": 19, "elbow": 28, "nod": 10}
    dance = Flow(
        body=[
            (1.6, plie),
            (2.3, plie),
            (5, high),
            (7, {"turn": -15 * side, "tilt": -13 * side, "shoulder": 13, "elbow": 20, "nod": -1}),
            (9, high),
            (10.7, {"turn": 0, "tilt": -26 * side, "shoulder": 17, "elbow": 25, "nod": 6}),
            (11.6, {"tilt": -23 * side, "elbow": 23}),
            (14, {"turn": -7 * side, "tilt": -5 * side, "shoulder": -12, "elbow": -14, "nod": -13}),
            (16, {}),
        ],
        light=[
            (0, breathe("pink", 0.1, 0.55, 3.2)),
            (2.4, over(breathe("pink", 0.32, 0.82, 4), run("white", 3.3, width=10, way=side)), 0.9),
            (8.8, over(burst("white", 2.5), glow("pink", 0.72)), 0.4),
            (10.5, breathe("pink", 0.18, 0.62, 4), 1.6),
            (13, glow("warm", 0.24), 3),
        ],
        beat=random.uniform(0.43, 0.46) / speed,
        size=size * random.uniform(0.93, 1.03),
    )
    move = dance.play(robot, "pink")
    await dance.at(2.6)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[hums softly] Mmm...")
        else:
            robot.say("[light, airy] Ooh...")
    await move
