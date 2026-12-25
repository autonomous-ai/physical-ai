import random


async def thank_you(robot, size=1.0, speed=1.0):
    """Looks up warmly, bows deeply, then adds a little nod of thanks as it comes back up."""
    cheek = random.choice((-1, 1)) * 9 * size
    bow = robot.move(
        {"elbow": 8 * size, "nod": 7 * size, "tilt": cheek, "hold": 0.4},
        {"shoulder": 13 * size, "elbow": -20 * size, "nod": -11 * size, "tilt": 0, "hold": 0.65},
        {"shoulder": 7 * size, "elbow": size, "nod": 7 * size, "hold": 0.2},
        {"elbow": -11 * size, "nod": -9 * size, "hold": 0.25},
        {"elbow": 0, "nod": 9 * size, "tilt": cheek, "hold": 0.5},
        pace=speed,
    )
    robot.light("warm", level=4, pattern={"kind": "breathe", "low": 1, "period_ms": 4200}, beside=bow)
    await bow
