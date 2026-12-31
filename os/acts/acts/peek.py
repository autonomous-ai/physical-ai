# Drawn by eye, as a child plays it from behind a table. With one lean to the side, viewers of a real lamp saw it come
# closer and go back: it has to be out of sight first.
import random

from pai_act.flow import Flow, glow


async def peek(robot, size=1.0, speed=1.0):
    """Ducks out of sight, peeks up on one side, ducks again, and peeks up on the other: playful, are you there?"""
    side = random.choice((-1, 1))
    low = {"shoulder": -16, "elbow": -29, "nod": -14, "turn": 0, "tilt": 0}

    def up(way):
        return {"shoulder": 0, "elbow": -4, "nod": 4, "turn": 15 * way * side, "tilt": -16 * way * side}

    dim, lit = glow("warm", 0.06), glow("yellow", 0.9)
    await Flow(
        body=[
            (0.9, low),
            (1.6, low),
            (2.6, up(1)),
            (3.7, up(1)),
            (4.5, low),
            (5.2, low),
            (6.2, up(-1)),
            (7.3, up(-1)),
            (8.7, {}),
        ],
        # Dark while it hides, and its whole face lit as it looks.
        light=[
            (0, glow("warm", 0.32)),
            (0.2, dim, 0.6),
            (1.8, lit, 0.7),
            (3.7, dim, 0.4),
            (5.4, lit, 0.7),
            (7.4, glow("warm", 0.32), 1.2),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot, "yellow")
