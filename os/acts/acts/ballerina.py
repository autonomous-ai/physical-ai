import random


async def ballerina(robot, size=1.0, speed=1.0):
    """Rises onto tiptoe, turns under a pink and white ribbon, balances and sinks into a curtsy."""
    side = random.choice((-1, 1))
    turn = 14 * side * size
    high = {"elbow": 20 * size, "shoulder": 16 * size, "nod": 10 * size}
    dance = robot.move(
        {"elbow": -11 * size, "shoulder": -8 * size, "turn": -turn, "seconds": 0.7},
        high | {"tilt": -11 * side * size, "seconds": 1.1},
        {"turn": turn, "tilt": 11 * side * size, "nod": 0, "seconds": 0.8},
        {"turn": -turn, "tilt": -11 * side * size, "nod": 10 * size, "seconds": 0.8},
        {"turn": turn, "tilt": 11 * side * size, "nod": 0, "seconds": 0.8},
        {"turn": 0, "tilt": -23 * side * size, "nod": 9 * size, "seconds": 0.5, "hold": 0.6},
        {"tilt": 0, "elbow": -14 * size, "shoulder": -12 * size, "nod": -11 * size, "seconds": 1.1, "hold": 0.5},
        hold=0,
        pace=speed,
    )
    # A white ribbon makes two turns on a rose-coloured ring.
    ribbon = [(255, 222, 240), (255, 170, 192), (250, 98, 154), (230, 65, 123), (189, 38, 94)]
    rose = (165, 42, 84)
    skirt = ribbon + [rose] * (32 - len(ribbon))
    frames = [skirt] * 10
    for step in range(0, 65, 2):
        offset = side * step % 32
        frames.append(skirt[offset:] + skirt[:offset])
    robot.light("pink", frames=frames, step_ms=round(125 / speed), beside=dance)
    await dance
