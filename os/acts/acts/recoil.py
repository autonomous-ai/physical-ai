# Mikhail Nilov, Pexels licence, 3.8–10.2 s, read by eye.
# https://www.pexels.com/video/shocked-man-looking-at-the-screen-6962693/
# He pulls away before the head tips, keeps his eyes on the screen, then slowly squares up.
import random

from pai_act.flow import Flow, burst, glow


async def recoil(robot, size=1.0, speed=1.0):
    """Flinches straight back in surprise, hangs there watching, then eases forward again."""
    side = random.choice((-1, 1))
    close = {"shoulder": 8, "elbow": -9, "nod": -3}
    back = {"shoulder": -17, "elbow": 16, "nod": -8, "turn": 2 * side}

    # The two links pull together. Tuck the chin last without letting the arm come forward.
    await Flow(
        body=[
            (0.8, close),
            (1.15, {"shoulder": 1, "elbow": -2, "nod": 3}),
            (1.6, {"shoulder": -10, "elbow": 9, "nod": 0, "turn": side}),
            (2, back),
            (4.85, back),
            (6.15, {"shoulder": -8, "elbow": 3, "nod": -7, "turn": side}),
            (7.8, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (1.25, burst((0.78, 0.92, 1), 1.6, low=0.55, start=8 * side), 0.2),
            (2, glow((0.45, 0.77, 1), 0.62), 0.8),
            (4.85, glow("warm", 0.4), 2.9),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size,
        follow=0.42,
    ).play(robot, "white")
