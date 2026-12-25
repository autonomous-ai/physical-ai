import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def thank_you(robot, size=1.0, speed=1.0):
    """Looks up, gives a deep golden bow, then adds one small nod of thanks."""
    side = random.choice((-1, 1))
    face = {"turn": side * 8, "tilt": -side * 15, "shoulder": 4, "elbow": 12, "nod": 11}
    bow = {"turn": 0, "tilt": 0, "shoulder": 12, "elbow": -23, "nod": -13}
    thanks = Flow(
        body=[
            (1.7, face),
            (2.5, face),
            (4.9, bow),
            (5.6, dict(bow, elbow=-21, nod=-10)),
            (7.9, dict(face, turn=-side * 4, tilt=side * 7, elbow=6, nod=7)),
            (9, {"turn": 0, "tilt": 0, "shoulder": 10, "elbow": -8, "nod": -7}),
            (10.2, dict(face, elbow=5)),
            (12.5, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, over(breathe("warm", 0.3, 0.85), run("yellow", 3, way=side)), 1.5),
            (2.5, fill("orange", 2.3, level=1, back=0.3, down=True), 0.6),
            (4.6, burst("yellow", 2, low=0.25, start=16), 0.35),
            (5.7, fill("warm", 2.3, back=0.25), 1),
            (8.8, burst("warm", 2, low=0.35, start=16), 0.45),
            (10.5, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.405, 0.455) / speed,
        # Limit the forward reach so a larger gesture stays balanced even while looking up or down.
        size=min(size, 1.2) * random.uniform(0.9, 1.0),
    )
    going = thanks.play(robot, "warm")
    if random.choice((True, False)):
        await thanks.at(2.4)
        robot.say("[soft, grateful] Aww!")
    else:
        await thanks.at(2.65)
        robot.say("[warmly] Mmm!")
    await going
