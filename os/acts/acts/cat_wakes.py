import random


async def cat_wakes(robot, size=1.0, speed=1.0):
    """Uncurls, stretches low along the table, then arches up like a cat waking from a nap."""
    reach = min(size, 1.12)
    cheek = random.choice((-1, 1)) * reach
    await robot.move(
        {"shoulder": -24 * reach, "elbow": -27 * reach, "nod": -14 * reach,
         "turn": 16 * cheek, "tilt": 19 * cheek, "hold": random.uniform(0.5, 0.8)},
        {"nod": -4 * reach, "tilt": 11 * cheek, "hold": 0.15},
        {"shoulder": 20 * reach, "elbow": -27 * reach, "nod": 12 * reach,
         "turn": 0, "tilt": 0, "seconds": 1.6, "hold": 0.6},
        {"shoulder": 13 * reach, "elbow": 25 * reach, "nod": -14 * reach, "hold": 0.3},
        {"shoulder": -6 * reach, "elbow": 13 * reach, "nod": 8 * reach, "tilt": -7 * cheek},
        hold=0.2, pace=speed,
    )
