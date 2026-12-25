import random

from pai_act.flow import Flow, breathe, burst, fill, over, run, twinkle


async def guess_who(robot, size=1.0, speed=1.0):
    """Hides its face, listens to each side in the dark, then pops up in a burst of gold with a giggle."""
    side = random.choice((-1, 1))
    hidden = {"shoulder": -22, "elbow": -29, "nod": -16, "turn": 0, "tilt": 0}
    game = Flow(
        body=[
            (2.5, hidden),
            (4.6, {"turn": 19 * side, "tilt": 17 * side, "nod": 8, "shoulder": -7, "elbow": -18}),
            (7.2, {"turn": -19 * side, "tilt": -17 * side, "nod": 4, "shoulder": -10, "elbow": -16}),
            (9, hidden),
            (10.1, hidden),
            (13.4, {"shoulder": 17, "elbow": 30, "nod": 13, "turn": 9 * side, "tilt": -12 * side}),
            (15.4, {"shoulder": 12, "elbow": 17, "nod": 6, "turn": 0, "tilt": 0, "sway": 8, "dip": 3}),
            (18.3, {}),
        ],
        light=[
            (0, fill("purple", 2.5, down=True)),
            (2.6, run("purple", 3.4, width=9, way=side), 0.5),
            (5.2, run("blue", 2.6, width=11, way=-side), 0.6),
            (8.2, fill("blue", 1.2, down=True, back=0), 0.6),
            (10.6, over(burst("white", 3.2, start=16), fill("yellow", 2.5)), 0.4),
            (13.7, twinkle("orange", low=0.28, beats=1.8)),
            (15.5, breathe("warm", 0.3, 0.7), 2.5),
        ],
        beat=random.uniform(0.43, 0.46) / speed,
        size=size,
    )
    going = game.play(robot, "yellow")
    await game.at(2.3)
    robot.say("[whispers] Pssst...")
    await game.at(7)
    robot.say("[curious, hushed] Hmm?")
    await game.at(12.5)
    if random.choice((True, False)):
        robot.say("[giggles] Ta-da!")
    else:
        robot.say("[delighted] Aha!")
    await going
