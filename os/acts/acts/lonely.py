import random


async def lonely(robot, size=1.0, speed=1.0):
    """Looks for company on either side, then folds in as the blue ring dwindles to one point."""
    side = random.choice((-1, 1))
    search = robot.move(
        {"turn": side * 21 * size, "nod": 9 * size, "elbow": 6 * size, "hold": 0.55},
        {"turn": -side * 20 * size, "tilt": -side * 12 * size, "seconds": 1.25, "hold": 0.6},
        {"turn": 0, "shoulder": -15 * size, "elbow": -17 * size, "nod": -15 * size,
         "tilt": side * 8 * size, "seconds": 1.45, "hold": 1.35},
        pace=speed,
    )
    fading = [[(0, 52, 142) if abs(i - 16) <= width else (0, 0, 4) for i in range(32)]
              for width in range(16, -1, -1)]
    robot.light("blue", frames=fading, step_ms=round(305 / speed), beside=search)
    await search
