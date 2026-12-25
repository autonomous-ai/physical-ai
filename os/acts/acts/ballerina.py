import random

from pai_act.flow import TALL, Flow, breathe, burst, glow, over, run


async def ballerina(robot, size=1.0, speed=1.0):
    """Dips in a plié, turns on tiptoe in a swirl of white, holds its balance and takes a deep curtsy."""
    side = random.choice((-1, 1))
    plie = {"turn": -20 * side, "tilt": -6 * side, "shoulder": -12, "elbow": -17, "nod": 5}
    poise = TALL | {"turn": 21 * side, "tilt": 10 * side, "nod": 6}
    dance = Flow(
        body=[
            (1.8, plie),
            (2.5, plie),
            (5.4, TALL | {"turn": -20 * side, "tilt": -9 * side}),
            (7, {"turn": 0, "tilt": 0, "nod": 3}),
            (8.6, poise),
            (10.5, poise),
            (11.7, {"turn": 8 * side, "tilt": 5 * side, "shoulder": 16, "elbow": 18, "nod": 2}),
            (13.9, {"turn": -11 * side, "tilt": -14 * side, "shoulder": -9, "elbow": -22, "nod": -17}),
            (14.4, {"elbow": -22}),
            (16.5, {}),
        ],
        light=[
            (0, breathe("white", 0.27, 0.67, 3.6)),
            (2.5, over(glow("blue", 0.38), run("white", 2.1, width=15, way=side)), 0.7),
            (8.6, over(burst("white", 2), glow("white", 0.89)), 0.25),
            (10.8, run("white", 3, width=17, back=0.22, way=-side), 1.5),
            (13.4, glow("warm", 0.2), 2.9),
        ],
        beat=random.uniform(0.44, 0.46) / speed,
        size=size * random.uniform(0.95, 1.02),
    )
    move = dance.play(robot, "white")
    await dance.at(1.8)
    if hasattr(robot, "say"):
        robot.say("[softly, poised] Plié...")
    await dance.at(8.65)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[delighted, airy] Pirouette!")
        else:
            robot.say("[breathless] Et voilà!")
    await move
