import random


async def thunderstorm(robot, size=1.0, speed=1.0):
    """Looks up into a blue storm and ducks at a flash of lightning, then flinches at a double strike."""
    side = random.choice((-1, 1))
    rumble = robot.move(
        {"nod": 16 * size, "turn": side * 15 * size, "seconds": 1.1, "hold": 0.3},
        {"nod": 5 * size, "elbow": -18 * size, "tilt": -side * 13 * size},
        {"turn": -side * 13 * size, "nod": 11 * size, "elbow": -5 * size, "seconds": 1.2},
        {"nod": 3 * size, "elbow": -18 * size, "tilt": side * 10 * size},
        {"tilt": 0, "turn": 0, "seconds": 0.9},
        hold=0.15, pace=speed,
    )
    cloud, bolt, rain = [(12, 18, 94)], [(230, 243, 255)], [(0, 68, 172)]
    sky = [cloud] * 6 + [bolt, bolt, rain] + [cloud] * 9 + [bolt, bolt, rain, rain, bolt, rain] + [cloud] * 5
    robot.light("blue", frames=sky, step_ms=max(150, round(200 / speed)), beside=rumble)
    await rumble
