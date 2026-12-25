# cottonbro studio, Pexels licence, 16.5–27.06 s, silent.
# https://www.pexels.com/video/man-contemporary-dancing-10274759/
# The hips trade sides every 0.66 s. Frame the face, fold low, stretch into
# profile, whip round at 6.8 s and tip the other way. Hold for the camera.
from pai_act.flow import Flow, burst, glow, run


async def dance_strike_a_pose(robot, size=1.0, speed=1.0):
    """Vogues for the camera, freezing in each pose as the ring flashes."""
    right = {"turn": 18, "shoulder": 13, "elbow": 6, "nod": -10, "tilt": -8}
    left = {"turn": -17, "shoulder": -8, "elbow": 3, "nod": 11, "tilt": 7}
    fold = {"turn": 8, "shoulder": -21, "elbow": -25, "nod": -9, "tilt": -13}
    profile = {"turn": 21, "shoulder": 18, "elbow": 28, "nod": -6, "tilt": 9}
    palm = {"turn": -18, "shoulder": 8, "elbow": 4, "nod": 12, "tilt": -7}
    lean = {"turn": 20, "shoulder": 20, "elbow": -1, "nod": 16, "tilt": 16}

    # The ring traces the dancer's hands between poses. The flash lands
    # with the head, a fifth of a beat after the base.
    light = [(0, glow("warm", 0.4))]
    for beat, side in [(2, 1), (4, -1), (6, 1), (9, 1), (12, -1), (14, 1)]:
        light.append((beat - 1.8, run("purple" if side > 0 else "pink", way=side, width=15, back=0.22), 0.5))
        light.append((beat - 0.25, burst((0.9, 0.96, 1), 1.2, low=0.28, start=side * 8), 0.18))
    light.append((14.2, glow((1, 0.49, 0.04), 0.85), 0.55))
    light.append((15, glow("warm", 0.4), 1))

    await Flow(
        body=[
            (0.6, {"turn": -6, "shoulder": -6, "elbow": -8, "nod": 4}),
            (1.8, right), (2.48, right),
            (3.8, left), (4.5, left),
            (5.8, fold), (6.62, fold),
            (7.55, {"turn": -10, "shoulder": -8, "elbow": -2, "nod": 12, "tilt": 4}),
            (8.8, profile), (9.5, profile),
            (10.6, {"turn": -8, "shoulder": -5, "elbow": 10, "nod": -12, "tilt": 12}),
            (11.8, palm), (12.4, palm),
            (13, {"turn": -2, "shoulder": 11, "elbow": -10, "nod": -4, "tilt": 2}),
            (13.8, lean), (14.8, lean),
            (15.8, {}),
        ],
        light=light,
        beat=0.66 / max(speed, 0.55),  # Keep the slowest take under 20 seconds.
        size=size,
        follow=2 / 3,
    ).play(robot, "purple")
