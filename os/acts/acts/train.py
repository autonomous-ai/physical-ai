import math
import random

from pai_act.flow import Flow, burst, glow, over, run


async def train(robot, size=1.0, speed=1.0):
    """Waits for green, chugs faster round a bend with spinning wheels of light and whistles up high."""
    side = random.choice((-1, 1))
    waiting = {"turn": -side * 14, "shoulder": -11, "elbow": -15, "tilt": side * 10, "nod": 9}

    def spokes(t, i):
        # Two opposite spokes gather speed with the pistons.
        angle = math.pi * (i / 16 - side * (0.17 * t + 0.025 * t * t))
        spoke = math.cos(angle) ** 6
        return (0.48 + 0.52 * spoke, 0.14 + 0.7 * spoke, 0.45 * spoke)

    engine = Flow(
        body=[
            (1.7, waiting),
            (2.5, waiting),
            (4, {"shoulder": 7, "elbow": 1, "nod": -7, "tilt": side * 17}),
            (5.6, {"turn": -side * 10, "shoulder": -9, "elbow": 17, "nod": 8}),
            (7, {"turn": -side * 5, "shoulder": 8, "elbow": 1, "nod": -7, "tilt": side * 9}),
            (8.3, {"turn": 0, "shoulder": -8, "elbow": 16, "nod": 7, "tilt": 0}),
            (9.5, {"turn": side * 6, "shoulder": 7, "elbow": 1, "nod": -6, "tilt": -side * 10}),
            (10.6, {"turn": side * 12, "shoulder": -7, "elbow": 15, "nod": 6, "tilt": -side * 16}),
            (11.6, {"turn": side * 16, "shoulder": 6, "elbow": 2, "nod": -6, "tilt": -side * 19}),
            (12.6, {"shoulder": -6, "elbow": 14, "nod": 5}),
            (14.1, {"turn": side * 9, "shoulder": 2, "elbow": 29, "nod": 15, "tilt": -side * 11}),
            (17, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.05, glow("red", 0.9), 0.6),
            (2.2, glow("green"), 0.35),
            (3.6, spokes, 1.1),
            (13.7, over(burst("white", 2.4), run("yellow", 1.5, way=side)), 0.4),
            (15, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.415, 0.45) / speed,
        # Limit the backstroke so a larger gesture stays balanced even while looking up or down.
        size=min(size, 1.65) * random.uniform(0.92, 1.0),
    )
    going = engine.play(robot, "yellow")
    if random.choice((True, False)):
        await engine.at(3)
        robot.say("[playful] Chugga chugga!")
    else:
        await engine.at(2.8)
        robot.say("[playful, rhythmic] Chuff, chuff, chuff!")
    await engine.at(13)
    robot.say("[excited, high pitch] Choo choo!")
    await going
