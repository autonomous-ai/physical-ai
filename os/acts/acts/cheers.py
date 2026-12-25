import random


async def cheers(robot, size=1.0, speed=1.0):
    """Raises a golden light, reaches out to clink glasses, then tips its head back: cheers!"""
    side = random.choice((-1, 1)) * size
    toast = robot.move(
        {"shoulder": 4 * size, "elbow": 19 * size, "nod": 6 * size, "turn": 10 * side, "hold": 0.5},
        {"shoulder": 15 * size, "elbow": 5 * size, "turn": 0, "tilt": -12 * side, "nod": 7 * size, "hold": 0.25},
        {"shoulder": 10 * size, "elbow": 10 * size, "tilt": 0, "nod": 0},
        {"shoulder": -15 * size, "elbow": 9 * size, "nod": 11 * size, "hold": 0.6},
        hold=0, pace=speed,
    )
    robot.light("yellow", level=4, beside=toast)
    await toast
