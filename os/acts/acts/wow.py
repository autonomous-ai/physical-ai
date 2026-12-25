import random


async def wow(robot, size=1.0, speed=1.0):
    """Rears up with a wide white ring, stares, then leans in for a closer look: wow!"""
    side = random.choice((-1, 1)) * size
    rise = robot.move(
        {"shoulder": -6 * size, "elbow": 20 * size, "nod": 11 * size, "hold": 0.8},
        {
            "shoulder": 13 * size, "elbow": 9 * size, "nod": 8 * size, "tilt": 9 * side,
            "seconds": 1.2, "hold": 0.7,
        },
        pace=speed,
    )
    robot.light("white", level=5, pattern={"kind": "breathe", "low": 2, "period_ms": 7000}, beside=rise)
    await rise
