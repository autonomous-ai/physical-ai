import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def woodpecker(robot, size=1.0, speed=1.0):
    """Cocks its red crest, drums twice on a trunk, climbs and drums twice more higher up."""
    side = random.choice((-1, 1))
    # Slide the shoulder forward as the elbow rises so both pairs strike the same trunk.
    low = {"turn": side * 14, "shoulder": -13, "elbow": -13, "tilt": -side * 8, "nod": 3}
    tap = {"turn": side * 17, "shoulder": 3, "elbow": -12, "tilt": -side * 3, "nod": 11}
    high = dict(low, shoulder=-2, elbow=8, nod=1)
    knock = dict(tap, shoulder=15, elbow=11, nod=10)
    crest = over(breathe("red", 0.35, 0.9, 2), run("orange", 3, way=side))
    bird = Flow(
        body=[
            (1.6, {"turn": side * 8, "shoulder": -6, "elbow": -6, "tilt": -side * 23, "nod": 9}),
            (2.65, low),
            (3.6, tap),
            (4.5, low),
            (5.4, tap),
            (6.6, low),
            (9, dict(high, tilt=side * 12, nod=9)),
            (10, high),
            (10.7, high),
            (11.6, knock),
            (12.7, high),
            (13.8, knock),
            (15, dict(high, tilt=-side * 18, nod=11)),
            (17, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, crest),
            (3.6, burst("orange", start=8 * side), 0.15),
            (4.35, crest, 0.4),
            (5.4, burst("orange", start=8 * side), 0.15),
            (6.4, fill("red", 2, back=0.2), 0.6),
            (11.6, burst("white", start=8 * side), 0.2),
            (12.4, crest, 0.5),
            (13.8, burst("white", start=8 * side), 0.2),
            (14.6, crest, 0.5),
            (15, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.41, 0.44) / speed,
        size=size * random.uniform(0.94, 1.0),
        follow=0.65,
    )
    going = bird.play(robot, "red")
    if random.choice((True, False)):
        await bird.at(3.35)
        robot.say("[playful, quick] Tok tok!")
    else:
        await bird.at(3.46)
        robot.say("[curious, quick] Tuk tuk?")
    await bird.at(11.35)
    robot.say("[excited, quick] Tock-tock!")
    await going
