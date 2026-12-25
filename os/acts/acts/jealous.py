import random


async def jealous(robot, size=1.0, speed=1.0):
    """Glows green, shoots two jealous looks to one side, then turns its nose up and away."""
    reach = min(size, 1.15)
    rival = random.choice((-1, 1)) * reach
    glare = {"turn": 18 * rival, "tilt": 14 * rival, "nod": -12 * reach}
    forward = {"turn": 0, "tilt": 0, "nod": 5 * reach}
    sulk = robot.move(
        glare | {"hold": 0.7},
        forward | {"shoulder": 12 * reach, "elbow": 6 * reach, "hold": 0.65},
        glare | {"shoulder": -5 * reach, "elbow": -8 * reach, "hold": 0.45},
        forward | {"shoulder": 20 * reach, "elbow": 15 * reach, "hold": 0.6},
        {"turn": -18 * rival, "tilt": -14 * rival, "shoulder": -15 * reach,
         "elbow": -9 * reach, "nod": 15 * reach, "hold": 1.1},
        hold=0.2, pace=speed,
    )
    robot.light("green", level=3, beside=sulk)
    await sulk
