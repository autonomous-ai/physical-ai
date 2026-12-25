# Learned from: https://commons.wikimedia.org/wiki/File:Rabbit_bobbing_up_and_down.webm, seconds 29 to 32, by Lisa Zins, CC BY 2.0.
import random

from pai_act.flow import Flow, breathe, glow


async def bob(robot, size=1.0, speed=1.0):
    """Bobs down and up twice, eyes ahead, with a little tilt on the last lift."""
    side = random.choice((-1, 1))
    # The ears dip behind the leaf twice. The back barely moves, and the eyes still look ahead.
    down = {"shoulder": -6, "elbow": -17, "nod": 10}
    up = {"shoulder": 4, "elbow": 7, "nod": -3}
    await Flow(
        body=[
            (0.75, down),
            (2, up),
            (2.25, up),
            (3.1, down | {"elbow": -13}),
            (3.95, up | {"tilt": 7 * side, "turn": -4 * side}),
            (5.1, {}),
        ],
        light=[
            (0, breathe("warm", 0.38, 0.78, beats=2.2)),
            (4, glow("warm", 0.4), 1),
        ],
        beat=0.57 / speed,
        size=size,
        follow=0.45,
    ).play(robot)
