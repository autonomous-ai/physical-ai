# Learned from: https://commons.wikimedia.org/wiki/File:European_Rabbit_2025_06_18_02.webm, seconds 3.5 to 10, by Alexis Lours, CC BY 4.0
# Half-second beats. Feet planted, neck long, chin up against the reach.
# A second small press at 6, a held look, then the shoulders come back.
import random

from pai_act.flow import LEAN, REAR, Flow, breathe, fill, glow


async def lean(robot, size=1.0, speed=1.0):
    """Leans in toward them with its face kept up, holds a moment and eases back: close, I'm with you."""
    side = random.choice((-1, 1))
    near = LEAN | {"turn": 0, "elbow": 6}
    listen = Flow(
        body=[
            (1.1, REAR | {"turn": 11 * side, "shoulder": -19, "nod": -13}),
            (3.1, near),
            (4.6, {"shoulder": 16, "elbow": 9, "nod": 14}),
            (6, near | {"turn": -5 * side}),
            (7.8, near | {"turn": -5 * side}),
            (9.3, {"turn": 0, "elbow": 11, "nod": 16}),
            (12.6, {}),
        ],
        light=[
            (0, glow("warm", 0.28)),
            (1, fill("warm", 2.2, back=0.25), 0.5),
            (3.2, breathe("warm", 0.55, 1, 5.6), 1.4),
            (8.5, glow("warm", 0.32), 4.1),
        ],
        beat=random.uniform(0.48, 0.5) / speed, size=size * random.uniform(0.94, 1),
    )
    await listen.play(robot, "warm")
