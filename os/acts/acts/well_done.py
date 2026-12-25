import random

from pai_act.flow import CHIN_UP, Flow, burst, fill, glow, over, twinkle


async def well_done(robot, size=1.0, speed=1.0):
    """Claps three times with its whole body, then rises proudly in a shower of gold for a job well done."""
    side = random.choice((-1, 1))
    ready = {"turn": -9 * side, "tilt": 10 * side, "shoulder": -7, "elbow": 2, "nod": 9}
    clap = {"turn": 3 * side, "tilt": -4 * side, "shoulder": 6, "elbow": -12, "nod": -6}
    up = {"turn": -3 * side, "tilt": 6 * side, "shoulder": -2, "elbow": 5, "nod": 7}
    crown = CHIN_UP | {"turn": -8 * side, "tilt": 11 * side}
    flash = burst("yellow", 0.85, low=0.08, start=16)
    praise = Flow(
        body=[
            (1.8, ready),
            (2.6, ready),
            (3.6, clap), (4.6, up),
            (5.6, clap), (6.6, up),
            (7.6, clap),
            (10, crown),
            (11.4, crown),
            (13.8, {}),
        ],
        light=[
            (0, fill("warm", 2, level=0.56, back=0.19)),
            (3.5, flash, 0.2),
            (5.5, flash, 0.2),
            (7.5, flash, 0.2),
            (8.2, fill("orange", 1.8), 0.4),
            (9.9, over(glow("yellow", 0.94), twinkle("white", low=0.15, beats=1.4)), 0.3),
            (11.7, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.45, 0.48) / speed,
        size=size * random.uniform(0.94, 1.04),
    )
    going = praise.play(robot, "yellow")
    if random.choice((True, False)):
        await praise.at(1.9)
        robot.say("[impressed] Ooh!")
    await praise.at(10.2)
    robot.say("[proud] Bravo!")
    await going
