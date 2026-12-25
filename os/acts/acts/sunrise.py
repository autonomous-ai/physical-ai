import random


async def sunrise(robot, size=1.0, speed=1.0):
    """Rises slowly from a deep blue crouch, spilling orange and then golden sunlight across the table."""
    reach = min(size, 1.12)
    east = random.choice((-1, 1)) * reach
    rise = random.uniform(3.6, 4.0)
    dawn = robot.move(
        {"shoulder": -25 * reach, "elbow": -28 * reach, "turn": 15 * east,
         "nod": -10 * reach, "seconds": 1.1, "hold": 0.3},
        {"shoulder": 14 * reach, "elbow": 27 * reach, "turn": -6 * east,
         "nod": -9 * reach, "seconds": rise, "hold": 0.8},
        pace=speed,
    )
    sky = [
        (2, 4, 48), (5, 8, 70), (25, 5, 66), (73, 4, 42),
        (146, 12, 8), (227, 45, 0), (255, 89, 0), (255, 140, 2),
        (255, 171, 8), (255, 197, 38),
    ]
    robot.light("warm", frames=[[colour] for colour in sky],
                step_ms=round(1000 * (1.4 + rise) / (speed * (len(sky) - 1))), beside=dawn)
    await dawn
