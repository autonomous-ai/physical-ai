# Mikhail Nilov, Pexels licence, 3.8–10.2 s, read by eye.
# https://www.pexels.com/video/shocked-man-looking-at-the-screen-6962693/
# He pulls away before the head tips, keeps his eyes on the screen, then slowly squares up.
import random

from pai_act.flow import Flow, burst, glow


async def recoil(robot, size=1.0, speed=1.0):
    """Flinches straight back in surprise, hangs there watching, then eases forward again."""
    side = random.choice((-1, 1))
    back = {"shoulder": -15, "elbow": 14, "nod": -8, "turn": 2 * side}

    # Pull both links back in the first 0.4 seconds: any quicker is more than the shoulder may give. Let the chin tuck last.
    await Flow(
        body=[
            (0.2, {"shoulder": -3.5, "elbow": 3.5, "turn": 0.5 * side}),
            (0.6, {"shoulder": -11.5, "elbow": 10.5, "nod": -5, "turn": 1.5 * side}),
            (0.85, back),
            (3.5, back),
            (4.8, {"shoulder": -8, "elbow": 3, "nod": -7, "turn": side}),
            (6.45, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.2, burst((0.78, 0.92, 1), 1.6, low=0.55, start=8 * side), 0.2),
            (0.95, glow((0.45, 0.77, 1), 0.62), 0.8),
            (3.5, glow("warm", 0.4), 2.9),
        ],
        beat=0.48 / speed,
        size=size,
        follow=0.16,
    ).play(robot, "white")
