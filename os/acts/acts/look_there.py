import random


async def look_there(robot, size=1.0, speed=1.0):
    """Points off to one side, checks back with you, then points and nods at the same spot."""
    scale = min(size, 1.08)
    side = random.choice((-1, 1)) * scale
    point = {"turn": 20 * side, "tilt": 12 * side, "shoulder": 14 * scale, "elbow": -10 * scale}
    await robot.move(
        point | {"nod": 10 * scale, "hold": 0.55},
        {"pose": "stand_plain", "tilt": -8 * side, "hold": 0.55},
        point | {"nod": 12 * scale},
        {"nod": -4 * scale},
        {"nod": 7 * scale, "hold": 1.0},
        hold=0, pace=speed,
    )
