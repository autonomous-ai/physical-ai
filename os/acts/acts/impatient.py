import random

from pai_act.flow import COIL, TALL, Flow, burst, glow, run


async def impatient(robot, size=1.0, speed=1.0):
    """Taps faster and faster, snaps a look away, rises in red and crumples with one long impatient sigh."""
    side = random.choice((-1, 1))
    watch = {"turn": 13 * side, "tilt": -12 * side, "shoulder": 4, "elbow": 5, "nod": 4}
    down = {"elbow": -6, "nod": -10, "tilt": -5 * side}
    taps = (2.3, 4.5, 6.3)
    away = {"turn": -19 * side, "tilt": 12 * side, "nod": 5, "shoulder": -6, "elbow": -8}
    waiting = Flow(
        body=[
            (1, watch), (2.1, down), (3.2, watch), (4.3, down), (5.2, watch), (6.1, down),
            (7.7, away), (8.4, away),
            (10.4, TALL | {"nod": 8, "turn": 0, "tilt": 0}), (11, {"nod": 8}),
            (14.2, COIL | {"nod": -13, "turn": -8 * side, "tilt": 12 * side}),
            (16.5, {}),
        ],
        light=[
            (0, run("yellow", 2.2, width=6)),
            *[(at - 0.3, burst("orange", 1.2, start=16), 0.2) for at in taps],
            (6.8, run("orange", 1.4, way=-side), 0.5),
            (8.5, glow("red"), 1.8), (11, glow("warm", 0.1), 3.2),
            (14.3, glow("warm", 0.38), 2),
        ],
        beat=random.uniform(0.44, 0.46) / speed, size=size * random.uniform(0.93, 1),
    )
    going = waiting.play(robot, "orange")
    await waiting.at(taps[0])
    robot.say("[impatient, clipped] Tch.")
    await waiting.at(taps[1])
    robot.say("[impatient, quickening] Tch, tch!")
    await waiting.at(11)
    if side > 0:
        robot.say("[long exasperated sigh] Haaaah.")
    else:
        robot.say("[frustrated, long sigh] Huuufff.")
    await going
