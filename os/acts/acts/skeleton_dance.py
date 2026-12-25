# Learned from: https://commons.wikimedia.org/wiki/File:The_Skeleton_Dance_%281929%29.webm
# 154.875–164.875 s, Walt Disney, 1929, US public domain. Adapt the half-second
# footfalls and the change from bent knees to long kicks to a single lamp.
import math
import random

from pai_act.flow import Flow, glow


async def skeleton_dance(robot, size=1.0, speed=1.0):
    """Shuffles low, rattles up tall and kicks to either side as white ribs dance around a violet ring."""
    side = random.choice((-1, 1))

    def ribs(beat, pixel):
        # The pairs climb the ring on one foot and come back down on the other.
        arc = min(pixel, 32 - pixel)
        swing = math.sin(math.pi * beat) * side
        stripe = (1 + math.cos(math.pi / 2 * (arc - 1.5 * swing))) / 2
        step = (1 + math.cos(math.pi * beat)) / 2
        bone = stripe * (0.3 + 0.7 * step)
        return (0.24 + 0.76 * bone, 0.04 + 0.96 * bone, 0.66 + 0.34 * bone)

    dance = Flow(
        body=[
            # Gather, then shuffle forward with the knees knocking.
            (0.7, {"elbow": 6, "nod": -4, "turn": -6 * side}),
            (2.9, {"turn": 4 * side, "shoulder": -17, "elbow": -22, "nod": 12, "dip": 3, "sway": 6}),
            (4.6, {"shoulder": 2, "elbow": 0, "turn": -8 * side, "nod": -9}),
            (5.5, {"shoulder": 6, "elbow": 5, "turn": 0, "nod": -6, "dip": 4}),
            # A high strut. The base turns first and the chin arrives on the beat.
            (7.8, {"shoulder": 20, "elbow": 25, "nod": 9, "turn": 7 * side}),
            (9.6, {"shoulder": 11, "elbow": 7, "nod": -10, "turn": -7 * side, "sway": 4}),
            (10.7, {"shoulder": 0, "elbow": -5, "turn": 4 * side, "dip": 1, "sway": 0}),
            # Long, alternating kicks, then one much deeper bend before the last rise.
            (11.8, {"turn": -19 * side, "shoulder": 14, "elbow": 10, "nod": 13}),
            (12.8, {"turn": 2 * side, "shoulder": -1, "elbow": -6, "nod": -6}),
            (13.8, {"turn": 20 * side, "shoulder": 15, "elbow": 11, "nod": 15}),
            (15.9, {"turn": -10 * side, "shoulder": -19, "elbow": -25, "nod": -10, "dip": 0}),
            (18.54, {"turn": 7 * side, "shoulder": 19, "elbow": 24, "nod": 16}),
            (19.7, {}),
        ],
        light=[
            (0, ribs), (10, glow("purple"), 0.7),
            (11.4, glow("white"), 0.6), (12, ribs, 0.6), (13.5, glow("white"), 0.5),
            (14, glow("purple", 0.27), 1.9), (16, ribs, 1.1), (18, glow("white"), 0.8),
            (18.9, glow("warm", 0.36), 1),
        ],
        beat=0.497 / speed, size=size,
    )
    await dance.play(robot, "purple")
