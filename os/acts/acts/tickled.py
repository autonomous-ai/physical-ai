import random

from pai_act.flow import CURL, Flow, burst, glow, over, run, twinkle


async def tickled(robot, size=1.0, speed=1.0):
    """Jerks away from a tickle, gasps, then squirms harder and harder until it doubles over laughing."""
    side = random.choice((-1, 1))
    recoil = {"turn": -17 * side, "tilt": 18 * side, "shoulder": -18, "elbow": -3, "nod": 15}
    gasp = {"turn": 3 * side, "tilt": -7 * side, "shoulder": 6, "elbow": 2, "nod": -6}
    flop = CURL | {"turn": 10 * side, "tilt": -16 * side}
    giggle = Flow(
        body=[
            (1.2, {"turn": 9 * side, "tilt": -6 * side, "shoulder": 9, "elbow": 3, "nod": -5}),
            (2.45, recoil),
            (2.95, recoil),
            (4.2, gasp),
            (5, gasp),
            (6, {"turn": -7 * side, "tilt": 8 * side, "shoulder": -6, "elbow": 11, "nod": 11}),
            (7, {"turn": 9 * side, "tilt": -11 * side, "shoulder": 7, "elbow": -5, "nod": -5}),
            (8.1, {"turn": -12 * side, "tilt": 13 * side, "shoulder": -7, "elbow": 13, "nod": 13}),
            (9.3, {"turn": 13 * side, "tilt": -15 * side, "shoulder": 8, "elbow": -7, "nod": -7}),
            (10.6, {"turn": -15 * side, "tilt": 17 * side, "shoulder": -5, "elbow": 12, "nod": 15}),
            (12.8, flop),
            (13.6, flop),
            (15.7, {}),
        ],
        light=[
            (0, run("yellow", 1.8, width=10, way=side)),
            (2.2, burst("pink", 2.4, start=16 - 8 * side), 0.24),
            (4, glow("orange", 0.27), 0.5),
            (5, over(twinkle("pink", 0.48, 1, 1.1), run("yellow", 1.7, width=19, way=-side)), 0.45),
            (8, over(twinkle("yellow", 0.24, 1, 0.8), run("pink", 1.2, width=21, way=side)), 0.35),
            (10.4, burst("yellow", 3, low=0.35), 0.2),
            (12.8, glow("pink", 0.31), 1.5),
        ],
        # Even a small squirm needs time for the head motor to reverse direction.
        beat=max(0.38, random.uniform(0.45, 0.475) / speed),
        size=size * random.uniform(0.95, 1.0),
        follow=0.6,
    )
    move = giggle.play(robot, "yellow")
    await giggle.at(2.45)
    if hasattr(robot, "say"):
        robot.say("[startled giggle] Eek!")
    await giggle.at(6)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[giggles uncontrollably] Hee hee hee!")
        else:
            robot.say("[laughing, out of breath] Ahahaha!")
    await move
