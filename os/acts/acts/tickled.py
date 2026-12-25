import random

from pai_act.flow import Flow, burst, glow, over, run, twinkle


async def tickled(robot, size=1.0, speed=1.0):
    """Recoils from a tickle, wriggles, pauses for breath and doubles over in a second fit of giggles."""
    side = random.choice((-1, 1))
    back = {"turn": -11 * side, "tilt": 16 * side, "shoulder": -11, "elbow": -6, "nod": 12}
    catch = {"turn": 4 * side, "tilt": -8 * side, "shoulder": 2, "elbow": -8, "nod": -10, "sway": 0, "dip": 0}
    giggle = Flow(
        body=[
            (1.3, {"turn": 8 * side, "tilt": -5 * side, "shoulder": 7, "elbow": 3, "nod": 0}),
            (2.8, back),
            (3.5, {"turn": -6 * side, "tilt": 7 * side, "sway": 8 * side, "side": 0.86, "throw": 0.75}),
            (4.8, {"turn": side, "tilt": 0, "shoulder": -2, "elbow": 12, "nod": 6, "dip": 4}),
            (6.4, catch),
            (7.6, catch),
            (
                9,
                {
                    "turn": 6 * side,
                    "tilt": -7 * side,
                    "shoulder": -3,
                    "elbow": 11,
                    "nod": 11,
                    "sway": 10 * side,
                    "dip": 5,
                },
            ),
            (10.7, {"turn": -3 * side, "tilt": 4 * side, "shoulder": 5, "elbow": 5, "nod": -1}),
            (
                12.6,
                {
                    "turn": -8 * side,
                    "tilt": 13 * side,
                    "shoulder": 5,
                    "elbow": -18,
                    "nod": -15,
                    "sway": 0,
                    "dip": 0,
                },
            ),
            (14.6, {}),
        ],
        light=[
            (0, run("yellow", 2.6, width=7, way=side)),
            (2.4, over(burst("orange", 2, start=16 - 8 * side), twinkle("yellow", beats=1.6)), 0.3),
            (5.2, glow("warm", 0.12), 1.2),
            (7, run("yellow", 1.9, width=10, way=-side), 0.6),
            (8.8, over(burst("yellow", 4, start=16 + 8 * side), twinkle("orange", beats=1.5)), 0.3),
            (12, glow("warm", 0.25), 2.5),
        ],
        beat=random.uniform(0.43, 0.46) / speed,
        size=size * random.uniform(0.95, 1.03),
    )
    move = giggle.play(robot, "yellow")
    await giggle.at(2.65)
    if hasattr(robot, "say"):
        robot.say("[startled giggle] Eek!")
    await giggle.at(8.9)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[giggles uncontrollably] Hee hee hee!")
        else:
            robot.say("[laughing, out of breath] Ahahaha!")
    await move
