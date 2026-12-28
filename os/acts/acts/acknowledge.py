import random

from pai_act.flow import Flow, glow


async def acknowledge(robot, size=1.0, speed=1.0):
    """Looks up at them and gives one clear nod, its light brightest at the bottom of it: I heard you."""
    side = random.choice((-1, 1))
    up = {"shoulder": 2, "elbow": 12, "nod": 11, "tilt": 3 * side}
    down = {"shoulder": 4, "elbow": 2, "nod": -20}
    await Flow(
        body=[(0.5, up), (0.8, up), (1.4, down), (1.55, down), (2.1, up), (2.5, up), (3.3, {})],
        light=[(0, glow("green", 0.35), 0.4), (0.8, glow("green", 1), 0.5), (1.7, glow("green", 0.5), 0.5), (2.5, glow("green", 0.3), 0.8)],
        beat=1 / speed,
        size=size,
        follow=0.3,
    ).play(robot, "green")
