import random


async def peacock(robot, size=1.0, speed=1.0):
    """Struts tall, showing off a fan of blue, green and gold that opens around its face and folds away."""
    side = random.choice((-1, 1)) * size
    parade = robot.move(
        {"elbow": -10 * size, "nod": -9 * size, "turn": -8 * side, "seconds": 0.5},
        {"shoulder": 15 * size, "elbow": 20 * size, "nod": 8 * size, "turn": 0, "seconds": 1.2},
        {"turn": 14 * side, "tilt": -10 * side, "nod": 3 * size, "seconds": 0.8, "hold": 0.2},
        {"elbow": 9 * size, "nod": -6 * size, "hold": 0},
        {"elbow": 20 * size, "turn": -14 * side, "tilt": 10 * side, "nod": 8 * size, "seconds": 1.0, "hold": 0.5},
        {"turn": 0, "tilt": 0, "nod": -8 * size, "shoulder": 4 * size, "elbow": 2 * size, "seconds": 0.9},
        hold=0.1,
        pace=speed,
    )
    # Blue eyes edged in gold. The fan opens from the middle, then folds back in.
    plume = [
        (0, 180, 86),
        (0, 210, 230),
        (0, 48, 255),
        (220, 102, 0),
        (0, 0, 160),
        (0, 50, 255),
        (0, 245, 254),
        (0, 95, 60),
    ]
    folded = (0, 6, 18)
    fan = [
        [plume[i % len(plume)] if abs(i - 15.5) < width else folded for i in range(32)]
        for width in range(0, 17, 2)
    ]
    robot.light(
        "cyan", frames=[fan[0]] * 2 + fan + [fan[-1]] * 16 + fan[::-1], step_ms=round(180 / speed), beside=parade
    )
    await parade
