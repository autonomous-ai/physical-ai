import random


async def boat_at_sea(robot, size=1.0, speed=1.0):
    """Rolls from side to side in blue light, pitching over a big wave and settling in its wake."""
    side = random.choice((-1, 1)) * size
    waves = robot.move(
        {"turn": 8 * side, "tilt": 18 * side, "elbow": 12 * size, "nod": 6 * size, "seconds": 0.9},
        {"turn": 0, "tilt": 0, "elbow": -12 * size, "nod": -8 * size, "seconds": 0.85},
        {"turn": -9 * side, "tilt": -18 * side, "elbow": 17 * size, "nod": 10 * size, "seconds": 1.1},
        {"turn": 0, "tilt": 0, "elbow": -10 * size, "nod": -6 * size, "seconds": 0.9},
        {"turn": 7 * side, "tilt": 16 * side, "elbow": 9 * size, "nod": 5 * size, "seconds": 0.85},
        {"turn": -4 * side, "tilt": -9 * side, "elbow": -5 * size, "nod": -3 * size, "seconds": 1.0},
        hold=0, pace=speed,
    )
    robot.light("blue", level=5, pattern={"kind": "breathe", "period_ms": 4000, "low": 3}, beside=waves)
    await waves
