import random


async def cheer(robot, size=1.0, speed=1.0):
    """Springs up twice in a shower of gold sparks, higher the second time."""
    side = random.choice((-1, 1)) * size
    jump = robot.move(
        {"shoulder": -9 * size, "elbow": -13 * size, "nod": -8 * size},
        {"shoulder": 7 * size, "elbow": 14 * size, "nod": 8 * size, "tilt": 13 * side},
        {"shoulder": -5 * size, "elbow": -8 * size, "nod": -6 * size, "tilt": 0},
        {"shoulder": 10 * size, "elbow": 19 * size, "nod": 10 * size, "tilt": -16 * side, "hold": 0.6},
        {"tilt": 12 * side, "nod": 6 * size, "elbow": 12 * size},
        hold=0.1, pace=speed,
    )
    gold, amber, spark = (255, 155, 8), (108, 27, 0), (255, 245, 165)
    burst = [[spark if (i - offset) % 4 == 0 else gold for i in range(32)] for offset in range(4)]
    # The bigger the jump, the longer it takes to reach the top.
    step = round(200 * max(0.65 / speed, size / min(1, speed)))
    sparks = [[amber]] * 4 + burst * 2 + [[amber]] * 2 + burst * 3 + [[gold]]
    robot.light("yellow", frames=sparks, step_ms=step, beside=jump)
    await jump
