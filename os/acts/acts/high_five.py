import random


async def high_five(robot, size=1.0, speed=1.0):
    """Holds five gold lights up for a high five, taps forward in a flash and bounces back."""
    side = random.choice((-1, 1))
    raised = {"elbow": 26 * size, "shoulder": 4 * size, "nod": 11 * size}
    slap = robot.move(
        raised | {"tilt": side * 16 * size, "hold": 1.15},
        {"shoulder": 17 * size, "tilt": 0, "nod": 0, "hold": 0.05},
        {"shoulder": -2 * size, "tilt": -side * 12 * size, "nod": 10 * size, "hold": 0.45},
        pace=speed,
    )
    gold = (192, 92, 0)
    fingers = [gold if (5 * i) % 32 < 14 else (0, 0, 0) for i in range(32)]
    robot.light("yellow", frames=[fingers] * 13 + [[(255, 245, 178)], [gold], [gold], [(78, 30, 0)]],
                step_ms=round(200 / speed), beside=slap)
    await slap
