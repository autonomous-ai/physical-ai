# Mikhail Nilov, Pexels licence, 3.8–10.2 s, read by eye.
# https://www.pexels.com/video/shocked-man-looking-at-the-screen-6962693/
# He pulls away before the head tips, keeps his eyes on the screen, then slowly squares up.
import random

from pai_act.flow import Flow, burst, glow


async def recoil(robot, size=1.0, speed=1.0):
    """Flinches straight back in surprise, hangs there watching, then eases forward again."""
    side = random.choice((-1, 1))
    close = {"shoulder": 9, "elbow": -2, "nod": -2, "turn": -3 * side, "tilt": 4 * side}
    back = {"shoulder": -19, "elbow": 8, "nod": 5, "turn": 15 * side, "tilt": -9 * side}
    # Pull the chin in after the jolt. Turn against the tilt to keep looking at the person.
    watch = dict(back, shoulder=-22, elbow=-2, nod=-12, turn=18 * side, tilt=-22 * side)
    await Flow(
        body=[
            (0.9, close),
            (2.4, back),
            (3.2, watch),
            (5.2, watch),
            (6.6, {"shoulder": -7, "elbow": 1, "nod": -5, "turn": 8 * side, "tilt": -9 * side}),
            (8.2, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (1.7, burst((0.78, 0.92, 1), 1.6, low=0.55, start=8 * side), 0.2),
            (2.6, glow((0.45, 0.77, 1), 0.62), 0.8),
            (5.2, glow("warm", 0.4), 2.9),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size * random.uniform(0.93, 1.0),
        follow=0.42,
    ).play(robot, "white")
