import random

from pai_act.flow import COIL, TALL, Flow, burst, glow, run


async def impatient(robot, size=1.0, speed=1.0):
    """Three impatient taps grow sharper, then a big red huff lifts the whole body and lets it crumple."""
    side = random.choice((-1, 1))
    watch = {"turn": 15 * side, "tilt": -10 * side, "shoulder": 4, "elbow": 5, "nod": 5}
    taps = (2.7, 4.7, 6.7)
    tick = run("yellow", 2, width=6)
    waiting = Flow(
        body=[
            (1.4, watch),
            (2.45, {"nod": -6, "elbow": -3, "tilt": -4 * side}), (3.45, watch),
            (4.45, {"nod": -10, "elbow": -7, "tilt": 3 * side}), (5.45, watch),
            (6.45, {"nod": -15, "elbow": -10, "tilt": 10 * side}),
            (7.5, {"turn": 0, "tilt": 0, "nod": 4, "shoulder": -5, "elbow": -5}),
            (8.3, {"nod": 4}),
            (10.2, TALL | {"nod": 8}), (10.8, {"nod": 8}),
            (14, COIL | {"nod": -13, "turn": -8 * side, "tilt": 12 * side}),
            (16.4, {}),
        ],
        light=[
            (0, tick),
            *[(at - 0.3, burst("orange", 1.6, start=16), 0.2) for at in taps],
            (7.3, glow("orange", 0.2), 0.7),
            (8.6, glow("red"), 1.6), (10.9, glow("warm", 0.1), 3.2),
            (14.3, glow("warm", 0.38), 2),
        ],
        beat=random.uniform(0.44, 0.465) / speed, size=size * random.uniform(0.93, 1),
    )
    going = waiting.play(robot, "orange")
    await waiting.at(taps[0])
    robot.say("[impatient, clipped] Tch. Tch.")
    await waiting.at(taps[2])
    robot.say("[impatient, sharper] Tch!")
    await waiting.at(10.8)
    if side > 0:
        robot.say("[long exasperated sigh] Haaaah.")
    else:
        robot.say("[frustrated, long sigh] Huuufff.")
    await going
