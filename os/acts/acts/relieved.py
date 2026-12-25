import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def relieved(robot, size=1.0, speed=1.0):
    """Glances both ways and holds its breath, then lets out a long sigh of relief as its shoulders drop."""
    side = random.choice((-1, 1))
    tense = {"turn": -3 * side, "tilt": 4 * side, "shoulder": 17, "elbow": 26, "nod": 13}
    exhale = Flow(
        body=[
            (1.4, {"turn": 14 * side, "tilt": -11 * side, "shoulder": -12, "elbow": -6, "nod": -8}),
            (3.1, {"turn": -14 * side, "tilt": 10 * side, "shoulder": -5, "elbow": 1, "nod": 2}),
            (5, tense),
            (6, tense),
            (7.9, {"turn": 4 * side, "tilt": -12 * side, "shoulder": 3, "elbow": -1, "nod": -8}),
            (9.5, {"turn": 8 * side, "tilt": -16 * side, "shoulder": -14, "elbow": -19, "nod": -7}),
            (11.5, {"turn": 4 * side, "tilt": -7 * side, "shoulder": -5, "elbow": -3, "nod": 6}),
            (13.5, {}),
        ],
        light=[
            (0, run("orange", 1.8, width=12, back=0.19, way=side)),
            (3, fill("orange", 2.3, level=0.83), 0.5),
            (6, over(burst("cyan", 3.1), fill("cyan", 3.3, down=True)), 0.4),
            (8, breathe("warm", 0.2, 0.68, 5), 1.8),
            (11.3, glow("warm", 0.27), 2),
        ],
        beat=random.uniform(0.46, 0.51) / speed,
        size=size * random.uniform(0.92, 1.05),
    )
    move = exhale.play(robot, "warm")
    await exhale.at(6.1)
    if hasattr(robot, "say"):
        if random.choice((True, False)):
            robot.say("[relieved, long exhale] Phewww...")
        else:
            robot.say("[sighs with relief] Whew!")
    await move
