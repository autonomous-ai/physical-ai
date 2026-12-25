import random


async def woodpecker(robot, size=1.0, speed=1.0):
    """Two sharp pecks, a climb, then two more in the same spot higher up, with a woodpecker’s red head."""
    turn = random.uniform(10, 14) * size
    # Each burst lands on one spot on the trunk. Climb between bursts.
    poses = []
    for height in (-7, 10):
        back = {"turn": -turn, "shoulder": -8 * size, "elbow": (height + 5) * size, "nod": 8 * size}
        strike = {"shoulder": 9 * size, "elbow": (height - 2) * size, "nod": -9 * size}
        poses.extend([back, strike] * 2)
        poses.append(dict(back, tilt=6 * size, hold=0.25))
    tapping = robot.move(*poses, hold=0, pace=speed)
    robot.light("red", level=4, beside=tapping)
    await tapping
