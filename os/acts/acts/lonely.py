import math
import random

from pai_act.flow import CURL, Flow, breathe


def one_light(beat, i):
    """All but one small light gone, and that one breathes."""
    k = 0.45 + 0.25 * math.sin(2 * math.pi * beat / 5)
    return (0.10 * k, 0.45 * k, 1.0 * k) if i in (15, 16, 17) else (0.0, 0.01, 0.04)


async def lonely(robot, size=1.0, speed=1.0):
    """Looks far to one side for somebody, and to the other: nobody. It sinks into itself till one small blue light is left, and lifts it to you."""
    side = random.choice((-1, 1))
    look = {"shoulder": 8, "elbow": 16, "nod": 4}
    down = CURL | {"shoulder": -10, "elbow": -24, "nod": -15}
    alone = Flow(
        body=[
            (2, look | {"turn": 21 * side, "tilt": 6 * side}), (3.4, look | {"turn": 21 * side, "tilt": 6 * side}),
            (6, look | {"turn": -21 * side, "tilt": -6 * side}), (7.2, look | {"turn": -21 * side, "tilt": -6 * side}),
            (11.4, down | {"turn": 0, "tilt": 7 * side}), (13, down),
            (15.4, {"shoulder": -4, "elbow": -10, "nod": 9, "tilt": 16 * side, "turn": 0}), (16.8, {"shoulder": -4, "elbow": -10, "nod": 9, "tilt": 16 * side, "turn": 0}),
            (19, {}),
        ],
        light=[(0, breathe("blue", 0.45, 0.65, 7)), (7.4, one_light, 4.2)],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = alone.play(robot, "blue")
    await alone.at(2.2)
    robot.say("[small, hopeful, soft] Hello?")
    await alone.at(8.4)
    robot.say("[long, sad sigh] Ohhh...")
    await going
