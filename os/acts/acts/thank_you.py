import random

from pai_act.flow import Flow, breathe, burst, glow, over, run


async def thank_you(robot, size=1.0, speed=1.0):
    """Brightens, dips its head in thanks, then looks back up with a warm glow."""
    side = random.choice((-1, 1))
    face = {"turn": side * 9, "tilt": -side * 16, "shoulder": 4, "elbow": 11, "nod": 12}
    nod = {"turn": 0, "tilt": 0, "shoulder": 6, "elbow": -1, "nod": -8}
    honey = (1, 0.6, 0.14)
    thanks = Flow(
        body=[
            (1.8, face),
            (2.6, face),
            (4.3, nod),
            (4.9, dict(nod, nod=-7)),
            (6.8, dict(face, turn=-side * 4, tilt=side * 8, shoulder=9, elbow=13, nod=15)),
            (8.1, {"turn": 0, "shoulder": 8, "tilt": side * 11, "nod": 12}),
            (10.6, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, over(breathe("warm", 0.3, 0.75), run("warm", 3.5, way=side)), 1.5),
            (3.4, glow("warm", 0.34), 1),
            (4.8, burst(honey, 4, low=0.68, start=16), 1.6),
            (7.3, glow("warm", 0.4), 3.1),
        ],
        beat=random.uniform(0.43, 0.48) / speed,
        size=min(size, 1.45) * random.uniform(0.9, 1.0),
    )
    going = thanks.play(robot, "warm")
    if random.choice((True, False)):
        await thanks.at(2.3)
        robot.say("[soft, grateful] Aww...")
    else:
        await thanks.at(2.6)
        robot.say("[touched] Oh!")
    await thanks.at(5.1)
    robot.say("[warmly] Thank you.")
    await going
