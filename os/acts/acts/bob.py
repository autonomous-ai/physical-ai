# Learned from: https://commons.wikimedia.org/wiki/File:Rabbit_bobbing_up_and_down.webm, seconds 29 to 32, by Lisa Zins, CC BY 2.0.
import random

from pai_act.flow import Flow, glow


async def bob(robot, size=1.0, speed=1.0):
    """Bobs down and up twice, lower the second time, eyes still on you."""
    side = random.choice((-1, 1))
    # The ears disappear behind the leaf. Keep the eyes forward as the whole body dips.
    up = {"shoulder": 5, "elbow": 7, "nod": -2}
    await Flow(
        body=[
            (1, {"shoulder": -21, "elbow": -24, "nod": 3}),
            (2.32, up),
            (3.85, {"shoulder": -27, "elbow": -30, "nod": 3}),
            (5.4, up | {"tilt": 7 * side, "turn": -4 * side}),
            (6.2, {}),
        ],
        light=[
            (0, glow("warm", 0.32)),
            (0.45, glow("warm", 0.82), 0.6),
            (1.1, glow("warm", 0.32), 0.95),
            (3.15, glow("warm"), 0.75),
            (3.95, glow("warm", 0.4), 1.2),
        ],
        beat=0.57 / speed,
        size=size,
        follow=0.25,
    ).play(robot)
