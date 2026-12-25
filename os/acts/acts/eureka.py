import random


async def eureka(robot, size=1.0, speed=1.0):
    """Puzzles over something, then shoots up with a bright yellow light and a decisive nod. Got it!"""
    side = random.choice((-1, 1)) * size
    idea = robot.move(
        {"turn": 8 * side, "tilt": 14 * side, "nod": -11 * size, "elbow": -12 * size, "seconds": 0.7},
        {"turn": -5 * side, "tilt": -8 * side, "seconds": 0.7, "hold": 0.5},
        {"turn": 0, "tilt": 0, "shoulder": 14 * size, "elbow": 19 * size, "nod": 11 * size, "hold": 0.8},
        {"nod": -6 * size, "elbow": 12 * size, "hold": 0},
        {"nod": 5 * size, "elbow": 18 * size, "hold": 0.4},
        hold=0.1,
        pace=speed,
    )
    dim, spark, gold = (8, 4, 1), (255, 248, 145), (240, 152, 0)
    robot.light(
        "yellow",
        frames=[[dim]] * 11 + [[spark]] * 3 + [[gold]] * 10 + [[dim]],
        step_ms=round(200 / speed),
        beside=idea,
    )
    await idea
