# Nobody's film: a head that sinks as its light goes, jerks up awake, and sinks lower still.
import random

from pai_act.flow import Flow, glow


async def doze(robot, size=1.0, speed=1.0):
    """Its head sinks lower and lower as its light goes out, jerks up awake, and sinks again: nodding off."""
    side = random.choice((-1, 1))
    low = {"shoulder": -4, "elbow": -14, "nod": -17, "tilt": 7 * side}
    awake = {"shoulder": 2, "elbow": 14, "nod": 8, "tilt": -2 * side}
    lower = {"shoulder": -10, "elbow": -25, "nod": -18, "tilt": 13 * side, "turn": 5 * side}
    await Flow(
        body=[
            (1.0, {"elbow": -4, "nod": -6}), (1.4, {"elbow": -3, "nod": -4}), (3.0, low), (3.5, low),
            (4.1, awake), (4.8, awake), (7.0, lower), (8.4, lower), (9.8, {}),
        ],
        light=[
            (0, glow("warm", 0.5)), (0.3, glow("warm", 0.03), 2.7), (3.55, glow("warm", 0.6), 0.3),
            (4.8, glow("warm", 0.02), 2.2), (8.4, glow("warm", 0.3), 1.4),
        ],
        beat=min(0.93 / speed, 19.7 / 11.5),  # one move is 20 s at most, however slow it's asked
        size=size,
        follow=0.3,
    ).play(robot, "warm")
