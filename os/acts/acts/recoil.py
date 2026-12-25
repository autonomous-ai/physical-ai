# Mikhail Nilov, Pexels licence, 3.8–10.2 s, read by eye.
# https://www.pexels.com/video/shocked-man-looking-at-the-screen-6962693/
# He pulls away before the head tips, keeps his eyes on the screen, then slowly squares up.
import random

from pai_act.flow import Flow, burst, glow


async def recoil(robot, size=1.0, speed=1.0):
    """Flinches straight back in surprise, hangs there watching, then eases forward again."""
    side = random.choice((-1, 1))
    back = {"shoulder": -22, "elbow": 24, "nod": -12, "turn": 5 * side}

    # Back at once, the two links together. Tuck the chin last without letting the arm come forward.
    await Flow(
        body=[
            (1.05, back),
            (3.8, back),
            (5.1, {"shoulder": -12, "elbow": 5, "nod": -9, "turn": 3 * side}),
            (6.75, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.15, burst((0.78, 0.92, 1), 1.6, low=0.55, start=8 * side), 0.2),
            (0.95, glow((0.45, 0.77, 1), 0.62), 0.8),
            (3.8, glow("warm", 0.4), 2.9),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size,
        follow=0.42,
    ).play(robot, "white")
