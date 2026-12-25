import random

from pai_act.flow import TALL, Flow, breathe, burst, glow, over, run


async def ballerina(robot, size=1.0, speed=1.0):
    """Dips in a plié, turns on tiptoe in a swirl of rose and lilac, holds its balance and takes a deep curtsy."""
    side = random.choice((-1, 1))
    plie = {"turn": -20 * side, "tilt": -6 * side, "shoulder": -12, "elbow": -17, "nod": 5}
    poise = TALL | {"turn": 21 * side, "tilt": 10 * side, "nod": 6}
    rose = (1.0, 0.18, 0.43)
    lilac = (0.52, 0.14, 1.0)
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
            (0, breathe(rose, 0.34, 0.82, 3.6)),
            (2.5, over(glow(lilac, 0.76), run(rose, 2.1, width=22, way=side)), 0.7),
            (8.5, over(burst(rose, 2.2), glow(lilac, 0.81)), 0.22),
            (10.8, over(glow(rose, 0.64), run(lilac, 2.8, width=21, way=-side)), 1),
            (13.8, over(burst(rose, 2.4), glow(lilac, 0.6)), 0.25),
            (15, glow(rose, 0.35), 1.5),
        ],
        beat=random.uniform(0.45, 0.465) / speed,
        size=size * random.uniform(0.95, 1.02),
    )
    move = dance.play(robot, "pink")
    await dance.at(1.95)
    if hasattr(robot, "say"):
        robot.say("[softly, poised] Plié...")
    await dance.at(14.1)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[delighted, airy] Et voilà!")
        else:
            robot.say("[breathless, proud] Voilà!")
    await move
