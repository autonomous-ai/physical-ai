import random


async def tickled(robot, size=1.0, speed=1.0):
    """Squirming and giggling, dodges a tickle that runs from cheek to cheek in pink."""
    side = random.choice((-1, 1))

    def squirm(away, chin, lift):
        return {"turn": 8 * away * size, "tilt": -16 * away * size, "nod": chin * size, "elbow": lift * size}

    giggle = robot.move(
        squirm(side, -8, -8) | {"hold": 0.25},
        squirm(side, 10, 5),
        squirm(side, -5, -5),
        squirm(-side, 11, 10),
        squirm(-side, -7, -5),
        squirm(-side, 9, 6),
        squirm(side, -9, -9),
        squirm(side, 9, 5),
        squirm(0, -3, -3) | {"hold": 0.3},
        hold=0,
        pace=speed,
    )
    # A trail of pink dots tickles one cheek and then the other.
    trail = [(255, 100, 120), (240, 16, 74), (114, 0, 32), (52, 0, 9)]
    frames = []
    for centre in (8, 8, 10, 8, 11, 14, 18, 23, 25, 22, 24, 21, 18, 14, 10, 8, 11, 9, 9):
        frames.append([trail[min(abs((side * i) % 32 - centre), len(trail) - 1)] for i in range(32)])
    robot.light("pink", frames=frames, step_ms=round(240 / speed), beside=giggle)
    await giggle
