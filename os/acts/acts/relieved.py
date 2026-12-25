import random

from pai_act.flow import COIL, TALL, Flow, breathe, fill, glow, run


async def relieved(robot, size=1.0, speed=1.0):
    """Glances both ways and holds its breath, then lets out a long sigh of relief as its shoulders drop."""
    side = random.choice((-1, 1))
    tense = TALL | {"turn": 0, "tilt": 0, "nod": 13, "sway": 3 * side, "side": 0.52, "throw": 0.5}
    slump = COIL | {"turn": 10 * side, "tilt": -18 * side, "nod": -9}
    exhale = Flow(
        body=[
            (1.3, {"turn": 15 * side, "tilt": -10 * side, "shoulder": -9, "elbow": -7, "nod": -6}),
            (2.8, {"turn": -15 * side, "tilt": 11 * side, "shoulder": -2, "elbow": 3, "nod": 3}),
            (4.6, tense),
            (6.5, tense),
            (8, {"sway": 0, "turn": 5 * side, "tilt": -11 * side, "shoulder": -1, "elbow": 0, "nod": -6}),
            (9.9, slump),
            (10.8, slump),
            (12.9, {"turn": 5 * side, "tilt": -7 * side, "shoulder": -6, "elbow": -6, "nod": 6}),
            (14.4, {}),
        ],
        light=[
            (0, run("orange", 1.6, width=14, back=0.27, way=side)),
            (2.8, fill("orange", 1.6, level=1), 0.4),
            (4.6, breathe("orange", 0.8, 1, 0.55), 0.3),
            (6.5, fill((0, 0.48, 1), 4.6, level=1, back=0.11, down=True), 0.4),
            (10.8, breathe("warm", 0.22, 0.76, 4.2), 1.6),
            (13.2, glow("warm", 0.35), 1.1),
        ],
        beat=random.uniform(0.49, 0.525) / speed,
        size=size * random.uniform(0.94, 1),
    )
    move = exhale.play(robot, "warm")
    await exhale.at(6.65)
    if hasattr(robot, "say"):
        if random.choice((True, False)):
            robot.say("[relieved, long exhale] Phewww...")
        else:
            robot.say("[sighs with relief] Whewww...")
    await move
