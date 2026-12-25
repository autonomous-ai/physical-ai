import random


async def rabbit(robot, size=1.0, speed=1.0):
    """Hops twice in pink, twitches its nose close to the ground, then sits up to listen."""
    side = random.choice((-1, 1)) * size
    crouch = {"shoulder": 6 * size, "elbow": -16 * size, "nod": 11 * size}
    spring = {"shoulder": -5 * size, "elbow": 9 * size, "nod": 5 * size}
    hops = robot.move(
        crouch,
        spring | {"turn": 6 * side},
        crouch | {"turn": 9 * side},
        spring | {"turn": 12 * side, "elbow": 12 * size},
        crouch | {"turn": 14 * side},
        {"nod": 2 * size},
        {"nod": 8 * size},
        {"nod": 2 * size},
        {"turn": 2 * side, "shoulder": 2 * size, "elbow": 20 * size, "tilt": -6 * side, "hold": 0.65},
        hold=0, pace=speed,
    )
    robot.light("pink", level=3, beside=hops)
    await hops
