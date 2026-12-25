import random


async def elephant(robot, size=1.0, speed=1.0):
    """Swings its trunk low across the table, then curls it high for a double trumpet like an elephant."""
    scale = min(size, 1.1)
    swing = random.choice((-1, 1)) * scale
    low = {"shoulder": 15 * scale, "elbow": -25 * scale, "nod": -14 * scale}
    up = {"shoulder": -15 * scale, "elbow": 28 * scale, "nod": 15 * scale}
    await robot.move(
        low | {"turn": -17 * swing, "seconds": 1.1},
        low | {"turn": 18 * swing, "seconds": 1.3},
        {"turn": 0, "shoulder": 12 * scale, "elbow": -16 * scale, "nod": -10 * scale},
        up | {"hold": 0.35},
        {"elbow": 13 * scale, "nod": -8 * scale},
        up | {"hold": 0.45},
        hold=0, pace=speed,
    )
