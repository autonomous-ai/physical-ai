# Learned from: https://commons.wikimedia.org/wiki/File:European_Rabbit_2025_06_18_02.webm, seconds 3.5 to 10, by Alexis Lours, CC BY 4.0
# Half-second beats. Feet planted, neck long, chin up against the reach.
# A second small press at 6, a held look, then the shoulders come back.
import random

from pai_act.flow import Flow, breathe, fill, glow


async def lean(robot, size=1.0, speed=1.0):
    """Leans in toward them with its face kept up, holds a moment and eases back: close, I'm with you."""
    side = random.choice((-1, 1))
    near = {"turn": 0, "shoulder": 24, "elbow": 3, "nod": 17}
    listen = Flow(
        body=[
            (1.4, {"turn": 17 * side, "shoulder": -24, "elbow": 3, "nod": -17}),
            (3.9, near | {"turn": 6 * side, "elbow": 10}),
            (5.9, near), (7.9, near),
            (9.4, {"turn": -5 * side, "shoulder": 18, "elbow": 11, "nod": 15}),
            (12.6, {}),
        ],
        light=[
            (0, glow("warm", 0.3)),
            (0.3, glow("warm", 0.12), 1.1),
            (1.4, fill("warm", 2.5, level=0.56, back=0.12), 0.5),
            (3.9, breathe((1, 0.78, 0.4), 0.48, 1, 6.2), 1.6),
            (8.3, glow("warm", 0.32), 3.8),
        ],
        beat=random.uniform(0.48, 0.5) / speed, size=size,
    )
    await listen.play(robot, "warm")
