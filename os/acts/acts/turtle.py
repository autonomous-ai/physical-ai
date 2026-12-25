import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def turtle(robot, size=1.0, speed=1.0):
    """Hides in a green shell, stretches its neck to look both ways and ducks back inside."""
    side = random.choice((-1, 1))
    shell = {"turn": side * 9, "tilt": -side * 13, "shoulder": -21, "elbow": -27, "nod": -16}
    peek = {"turn": -side * 20, "tilt": side * 14, "shoulder": 4, "elbow": -10, "nod": 10}
    tucked = over(breathe("green", 0.07, 0.35, 3), run("green", 4, width=5, way=side))
    neck = Flow(
        body=[
            (1.9, shell),
            (3.1, shell),
            (4.5, dict(shell, shoulder=-17, elbow=-20, tilt=0, nod=1)),
            (7, peek),
            (8.7, {"turn": 0, "tilt": 0, "shoulder": 14, "elbow": -8, "nod": 5}),
            (10.7, dict(peek, turn=side * 20, tilt=-side * 18, shoulder=19, elbow=-3, nod=15)),
            (11.4, {"nod": 15}),
            (13.7, shell),
            (14.6, shell),
            (17, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, tucked, 1.6),
            (3.4, fill("green", 6.7, back=0.25), 1.3),
            (10.6, burst((0.6, 1, 0.2), 2, low=0.25), 0.3),
            (11.5, fill("green", 2.2, down=True), 0.6),
            (13.2, tucked),
            (14.8, glow("warm", 0.4), 2.2),
        ],
        beat=random.uniform(0.43, 0.45) / speed,
        # Limit the forward reach so a larger gesture stays balanced even while looking up or down.
        size=min(size, 1.1) * random.uniform(0.93, 1.0),
    )
    going = neck.play(robot, "green")
    if random.choice((True, False)):
        await neck.at(5.5)
        robot.say("[whispers] Hmmm?")
    else:
        await neck.at(6.1)
        robot.say("[curious, soft] Ooh?")
    await neck.at(11.2)
    robot.say("[gasps] Oh!")
    await going
