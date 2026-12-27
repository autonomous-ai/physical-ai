# Nobody's film: a head that sinks as its light goes, catches itself halfway, and sinks once more.
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def doze(robot, size=1.0, speed=1.0):
    """Its head sinks slowly as its light goes low, it catches itself, and sinks again: a little sleepy."""
    side = random.choice((-1, 1))
    await Flow(
        body=[
            (3.2, {"nod": -13, "elbow": -6, "tilt": 3 * side}),
            (3.8, {"nod": -13, "elbow": -6, "tilt": 3 * side}),
            (4.3, {"nod": -4, "elbow": -2, "tilt": 0}),
            (5.2, {"nod": -4, "elbow": -2, "tilt": 0}),
            (8.6, {"nod": -16, "elbow": -9, "tilt": 5 * side}),
            (10.4, {"nod": -16, "elbow": -9, "tilt": 5 * side}),
            (12.6, {}),
        ],
        light=[
            (0, glow("warm", 0.45)),
            (0.4, glow("warm", 0.12), 2.8),
            (3.9, glow("warm", 0.4), 0.3),
            (5.4, glow("warm", 0.08), 3),
            (10.6, glow("warm", 0.35), 2),
        ],
        beat=0.5 / speed,
        size=size,
    ).play(robot, "warm")
