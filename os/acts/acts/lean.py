# Learned from: https://commons.wikimedia.org/wiki/File:European_Rabbit_2025_06_18_02.webm, seconds 3.5 to 10, by Alexis Lours, CC BY 4.0
# Half-second beats. Feet planted, neck long, chin up against the reach.
# A second small press at 6, a held look, then the shoulders come back.
import random

from pai_act.flow import Flow, breathe, glow


NEEDS = ("body", "light")


async def lean(robot, size=1.0, speed=1.0):
    """Leans in toward them, tips its head and stays close a moment, its light warming: I'm with you."""
    side = random.choice((-1, 1))
    # Forward and down to the person's own height. The turn goes against the tilt, so the face stays with them.
    near = {"shoulder": 21, "elbow": -9, "nod": 16, "turn": 9 * side, "tilt": -23 * side}
    listen = Flow(
        body=[
            (1, {"shoulder": -7, "elbow": 9, "nod": 3}),
            (3.4, near),
            (5.2, near | {"shoulder": 18, "elbow": -6, "tilt": -19 * side}),
            (7, near | {"tilt": -25 * side}),
            (8, near | {"tilt": -25 * side}),
            (11.4, {}),
        ],
        light=[
            (0, glow("warm", 0.28)),
            (1, glow("warm", 0.95), 2.4),
            (3.6, breathe("warm", 0.6, 1, 4.4), 1),
            (8.5, glow("warm", 0.32), 4.1),
        ],
        beat=random.uniform(0.48, 0.5) / speed, size=size * random.uniform(0.94, 1),
    )
    await listen.play(robot, "warm")
