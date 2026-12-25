import random

from pai_act.flow import Flow, breathe, burst, glow, over, run


async def eureka(robot, size=1.0, speed=1.0):
    """Puzzles over something, then shoots up with a bright yellow light and a decisive nod. Got it!"""
    side = random.choice((-1, 1))
    puzzle = {"turn": -7 * side, "tilt": -13 * side, "shoulder": -9, "elbow": -12, "nod": -9}
    idea = Flow(
        body=[
            (1.8, {"turn": 10 * side, "tilt": 16 * side, "shoulder": -4, "elbow": -7, "nod": -12}),
            (3.6, puzzle),
            (4.5, puzzle),
            (6.7, {"turn": 3 * side, "tilt": 2 * side, "shoulder": 18, "elbow": 26, "nod": 15}),
            (7.8, {"turn": 4 * side, "tilt": -4 * side, "shoulder": 16, "elbow": 23, "nod": 12}),
            (9, {"turn": 0, "tilt": 2 * side, "shoulder": 8, "elbow": 10, "nod": -12}),
            (10.2, {"turn": -2 * side, "tilt": -2 * side, "shoulder": 12, "elbow": 18, "nod": 6}),
            (12.5, {}),
        ],
        light=[
            (0, run("orange", 2.2, width=6, back=0.04, way=side)),
            (3.6, glow("warm", 0.05), 0.8),
            (4.7, over(burst("white", 3), burst("yellow", 5, low=0.7, start=16)), 0.25),
            (6.6, breathe("yellow", 0.75, 1, 2), 0.8),
            (9.5, glow("warm", 0.27), 3),
        ],
        beat=random.uniform(0.46, 0.50) / speed,
        size=size * random.uniform(0.94, 1.04),
    )
    move = idea.play(robot, "yellow")
    await idea.at(5)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[gasps, delighted] Aha!")
        else:
            robot.say("[excited] Oh!")
    await move
