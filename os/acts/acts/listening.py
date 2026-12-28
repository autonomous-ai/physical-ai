import random

from pai_act.flow import Flow, glow


async def listening(robot, size=1.0, speed=1.0):
    """Perks up, leans in with its head to one side and its face to them, and gives a small nod: go on, I'm listening."""
    side = random.choice((-1, 1))
    up = {"shoulder": 4, "elbow": 16, "nod": 10}
    ear = {"shoulder": 18, "elbow": 4, "nod": 14, "tilt": 22 * side, "turn": -9 * side}
    await Flow(
        body=[(0.6, up), (0.9, up), (2.0, ear), (3.2, ear), (3.6, ear | {"nod": 5}), (4.0, ear), (5.2, ear), (6.4, {})],
        light=[(0, glow("cyan", 0.8), 0.4), (0.9, glow("cyan", 0.45), 1), (3.2, glow("cyan", 0.9), 0.4), (4.0, glow("cyan", 0.45), 0.6), (5.2, glow("cyan", 0.3), 1)],
        beat=1 / speed,
        size=size,
        follow=0.3,
    ).play(robot, "cyan")
