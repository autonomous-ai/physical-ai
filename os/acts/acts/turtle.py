import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def turtle(robot, size=1.0, speed=1.0):
    """Tucks into its shell, stretches its neck out slowly, startles and hides before one last peek."""
    side = random.choice((-1, 1))
    shell = {"turn": side * 6, "tilt": -side * 7, "shoulder": -23, "elbow": -29, "nod": -15}
    out = {"turn": -side * 16, "tilt": side * 18, "shoulder": 18, "elbow": -6, "nod": 15}
    tucked = over(breathe("green", 0.04, 0.12, 3), run("green", 5, width=3, way=side))
    neck = Flow(
        body=[
            (2, shell),
            (4, shell),
            (5.6, dict(shell, shoulder=-16, elbow=-19, tilt=0, nod=4)),
            (8.9, out),
            (9.8, out),
            (12.1, shell),
            (13.5, shell),
            (15.7, {"turn": side * 9, "tilt": -side * 19, "shoulder": 7, "elbow": -6, "nod": 14}),
            (17.5, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, tucked, 1.6),
            (4, fill("green", 4.6, back=0.14), 1.2),
            (9.55, burst((0.75, 1, 0.3), 1), 0.2),
            (10.1, tucked, 1.5),
            (13.6, fill("green", 2, back=0.14), 0.7),
            (15.7, glow("warm", 0.4), 1.8),
        ],
        beat=random.uniform(0.42, 0.44) / speed,
        # Keep the long stretch balanced while looking up or down.
        size=min(size, 1.08) * random.uniform(0.93, 1.0),
        follow=0.7,
    )
    going = neck.play(robot, "green")
    if random.choice((True, False)):
        await neck.at(6)
        robot.say("[tentative whisper] Psst?")
    else:
        await neck.at(6.5)
        robot.say("[curious, quiet] Oooh?")
    await neck.at(9.6)
    robot.say("[startled] Eep!")
    await going
