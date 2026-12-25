import random

from pai_act.flow import TALL, Flow, burst, glow, run


async def conductor(robot, size=1.0, speed=1.0):
    """Counts in, conducts four broad strokes with a flash on each beat and cuts the light dead on the upbeat."""
    side = random.choice((-1, 1))
    ready = {"turn": 0, "tilt": 0, "shoulder": 16, "elbow": 22, "nod": 13}
    down = {"turn": 0, "tilt": 0, "shoulder": 3, "elbow": -23, "nod": -17}
    inside = {"turn": -21 * side, "tilt": -17 * side, "shoulder": -15, "elbow": -10, "nod": 4}
    outside = {"turn": 21 * side, "tilt": 17 * side, "shoulder": 14, "elbow": 9, "nod": 5}
    up = TALL | {"turn": 0, "tilt": 0, "nod": 15}
    baton = Flow(
        body=[
            (1.7, ready),
            (2.2, ready),
            (4.6, down),
            (7, inside),
            (9.4, outside),
            (11.8, up),
            (13.3, up),
            (15.5, {}),
        ],
        light=[
            (0, run("white", 2.2, way=side)),
            (2.2, glow("blue", 0.32), 0.5),
            (4.4, burst("orange", 2.8, start=16), 0.19),
            (6.8, burst("cyan", 2.8, start=16 - 8 * side), 0.19),
            (9.2, burst("pink", 2.8, start=16 + 8 * side), 0.19),
            (11.4, burst("yellow", 2), 0.15),
            (11.95, glow("off"), 0.08),
        ],
        size=size * random.uniform(0.93, 1.0),
        beat=random.uniform(0.47, 0.495) / speed,
        follow=0.65,
    )
    move = baton.play(robot, "white")
    await baton.at(1.7)
    if hasattr(robot, "say"):
        if random.choice((True, False)):
            robot.say("[crisp count-in] A-one, two!")
        else:
            robot.say("[energetic count-in] And a-one!")
    await baton.at(11.95)
    if hasattr(robot, "say"):
        robot.say("[crisp, staccato] Tut!")
    await move
