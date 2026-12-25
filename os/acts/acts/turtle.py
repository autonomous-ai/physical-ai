import random


async def turtle(robot, size=1.0, speed=1.0):
    """Tucks its head into a green shell, stretches its neck out slowly to look both ways, then pulls back in."""
    side = random.choice((-1, 1))
    shell = {"shoulder": -20 * size, "elbow": -20 * size, "nod": -11 * size, "turn": -14 * size, "tilt": -13 * size}
    crawl = robot.move(
        dict(shell, hold=0.7),
        {"shoulder": 2 * size, "tilt": 0, "elbow": -14 * size, "nod": 10 * size, "turn": side * 12 * size, "seconds": 1.1},
        {"shoulder": 16 * size, "elbow": -6 * size, "turn": -side * 12 * size, "seconds": 1.2},
        dict(shell, hold=0.55),
        pace=speed,
    )
    robot.light("green", level=4, pattern={"kind": "breathe", "low": 1, "period_ms": 4000}, beside=crawl)
    await crawl
