import random

from pai_act.flow import Flow, burst, glow, over, run


async def conductor(robot, size=1.0, speed=1.0):
    """Raises a baton and counts in two bars of four, beating down, in, out and up before the cutoff."""
    side = random.choice((-1, 1))
    ready = {"turn": 0, "tilt": 0, "shoulder": 13, "elbow": 14, "nod": 13}
    # Two bars of four. The baton falls, crosses in, sweeps out, then lifts.
    bars = [(1.5, ready), (2.1, ready)]
    for start, strength in ((3.5, 0.72), (7.5, 1)):
        across = side * strength
        bars.extend(
            [
                (start, {"turn": 0, "tilt": 0, "shoulder": 8, "elbow": -7 * strength, "nod": -13 * strength}),
                (start + 1, {"turn": -14 * across, "tilt": -11 * across, "elbow": 5, "nod": 1}),
                (start + 2, {"turn": 14 * across, "tilt": 12 * across, "elbow": 12, "nod": 0}),
                (start + 3, ready),
            ]
        )
    bars.extend(
        [
            (12, {"turn": -8 * side, "tilt": 10 * side, "shoulder": 6, "elbow": 0, "nod": -11}),
            (12.6, {"nod": -11}),
            (14, {}),
        ]
    )
    baton = Flow(
        body=bars,
        light=[
            (0, glow("white", 0.44)),
            (1.5, run("white", 2, way=side), 0.4),
            (3.5, over(burst("yellow", 1.6), run("white", 4, way=side)), 0.1),
            (7.5, over(burst("yellow", 2), run("white", 4, width=14, way=side)), 0.1),
            (11.7, burst("white", 1.3), 0.25),
            (12.5, glow("warm", 0.24), 1),
        ],
        size=size * random.uniform(0.9, 1.0),
        beat=random.uniform(0.50, 0.53) / speed,
    )
    move = baton.play(robot, "white")
    await baton.at(1.5)
    if hasattr(robot, "say"):
        if random.choice((True, False)):
            robot.say("[crisp count-in] A-one, two!")
        else:
            robot.say("[energetic count-in] And a-one!")
    await baton.at(12)
    if hasattr(robot, "say"):
        robot.say("[crisp, staccato] Tut!")
    await move
