import random


async def red_light_green_light(robot, size=1.0, speed=1.0):
    """Turns aside and bobs on green, then faces you and freezes on red. Two rounds of red light, green light."""
    side = random.choice((-1, 1)) * size
    for way in (side, -side):
        away = {"turn": 14 * way, "tilt": 13 * way}
        go = robot.move(
            away | {"nod": 8 * size, "elbow": 10 * size},
            {"nod": -4 * size, "elbow": -4 * size},
            {"nod": 8 * size, "elbow": 10 * size, "hold": random.uniform(0.4, 0.8)},
            hold=0, pace=speed,
        )
        robot.light("green", level=5, beside=go)
        await go
        freeze = robot.move(
            {"shoulder": 9 * size, "elbow": -9 * size, "nod": -5 * size, "hold": random.uniform(1.1, 1.6)},
            pace=speed,
        )
        robot.light("red", level=5, beside=freeze)
        await freeze
