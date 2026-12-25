# Learned from: https://archive.org/details/202479_Home_Movie_004386, 612.75–620.25 s.
# Prelinger Archives, silent home movie. Filmmaker and licence unlisted. Motion study only.
from math import pi, sin

from pai_act.flow import Flow, burst, glow


def _heels(beat, pixel):
    # Two pools of light rock against the hips. Each catches at the end of a twist.
    hip = sin(pi * beat)
    edge = sin(2 * pi * pixel / 32 - 0.9 * hip)
    gold = ((1 + edge) / 2) ** 2 * (0.62 + 0.34 * hip)
    pink = ((1 - edge) / 2) ** 2 * (0.62 - 0.34 * hip)
    return gold + pink, 0.68 * gold + 0.08 * pink, 0.46 * pink


async def dance_twist(robot, size=1.0, speed=1.0):
    """Twists from heel to heel, sinks low on bent knees and springs up to one side."""
    # One beat to wind up. The dancer crosses feet twice, sinks in two steps,
    # then turns almost in profile at 6.7 s. The head trails the hips.
    beat = max(0.68, min(1, 0.8 / speed))
    # Shorten the stride at faster tempos so the spring stays on the beat.
    await Flow(
        body=[
            (0.42, {"turn": 6, "shoulder": -4, "elbow": -6, "nod": -5}),
            (1.4, {"turn": -3, "shoulder": 17, "elbow": 23, "nod": 7, "sway": 8, "throw": 0.35, "dip": 4}),
            (2.4, {"turn": -2, "shoulder": 4, "elbow": 3, "nod": 0, "sway": 12, "dip": 5}),
            (3.6, {"turn": -4, "shoulder": 13, "elbow": 19, "nod": -3, "sway": 11}),
            (4.9, {"turn": -6, "shoulder": 1, "elbow": -4, "nod": -9, "sway": 12}),
            (6.15, {"turn": 1, "shoulder": 9, "elbow": 12, "nod": -12, "sway": 14}),
            (7.15, {"turn": -2, "shoulder": -10, "elbow": -9, "nod": 0, "dip": 6}),
            (8.3, {"turn": 1, "shoulder": -23, "elbow": -24, "nod": 10, "sway": 13, "dip": 4}),
            (9, {"turn": 3, "shoulder": -4, "elbow": 0, "nod": 2, "sway": 7, "dip": 0}),
            (9.72, {"turn": -19, "shoulder": 12, "elbow": 18, "nod": 8, "sway": 0}),
            (10.45, {"turn": -18, "shoulder": 19, "elbow": 26, "nod": 3, "tilt": 9}),
            (11.7, {}),
        ],
        light=[
            (0, _heels),
            (9.35, burst("yellow", beats=1.6, start=16), 0.25),
            (10.6, glow("warm", 0.35), 1.2),
        ],
        beat=beat,
        size=min(size, 1.28 * beat),
    ).play(robot)
