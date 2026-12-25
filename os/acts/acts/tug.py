import random


async def tug(robot, size=1.0, speed=1.0):
    """Reaches forward and pulls back hard twice, bracing further back on the second tug."""
    side = random.choice((-1, 1))
    reach = {"shoulder": 14 * size, "elbow": -10 * size, "nod": 10 * size, "tilt": 0}
    pull = {"shoulder": -12 * size, "elbow": 8 * size, "nod": -8 * size, "tilt": side * 12 * size}
    await robot.move(
        reach | {"turn": side * 9 * size, "hold": 0.35},
        pull | {"hold": 0.55},
        reach | {"seconds": 1.2},
        pull | {"shoulder": -19 * size, "tilt": side * 18 * size, "hold": 0.55},
        {"shoulder": -6 * size, "tilt": 0, "nod": 5 * size},
        hold=0.1, pace=speed,
    )
