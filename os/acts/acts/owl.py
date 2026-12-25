import random


async def owl(robot, size=1.0, speed=1.0):
    """Cocks its head, swivels from side to side on its perch and fixes two amber eyes on you like an owl."""
    side = random.choice((-1, 1))
    sweep = side * random.uniform(52, 57) * size
    perch = {"elbow": 13 * size, "shoulder": 6 * size, "nod": -6 * size}
    perched = robot.move(
        perch | {"tilt": side * 23 * size, "hold": 0.4},
        {"turn": sweep, "tilt": 0, "hold": 0.4},
        {"turn": -sweep, "hold": 0.4},
        {"turn": 0, "tilt": -side * 20 * size, "hold": 0.25},
        pace=speed,
    )
    eyes = [(220, 114, 8) if i % 16 in (7, 8, 9) else (12, 4, 0) for i in range(32)]
    robot.light("orange", pixels=eyes, beside=perched)
    await perched
