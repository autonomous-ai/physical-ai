# Learned from: https://commons.wikimedia.org/wiki/File:The_Skeleton_Dance_%281929%29.webm
# 154.875–164.875 s, Walt Disney, 1929, US public domain. Adapt the half-second
# footfalls and the change from bent knees to long kicks to a single lamp.
import math
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def dance_skeleton(robot, size=1.0, speed=1.0):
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
            (1, {"elbow": 3, "shoulder": -3, "nod": 9, "turn": -15 * side, "tilt": 12 * side}),
            (2.9, {"turn": 4 * side, "shoulder": -17, "elbow": -22, "nod": 12, "tilt": 0, "dip": 3, "sway": 6}),
            (4.6, {"shoulder": -4, "elbow": -6, "turn": -12 * side, "nod": -9}),
            # A high strut: up on one side, down through the knees, up on the other. The skull lolls against each step.
            (6.6, {"shoulder": 21, "elbow": 24, "nod": 12, "turn": 18 * side, "tilt": -20 * side, "dip": 0, "sway": 0}),
            (8.4, {"shoulder": -7, "elbow": -13, "nod": -10, "turn": -4 * side, "tilt": 10 * side}),
            (10.2, {"shoulder": 20, "elbow": 24, "nod": 12, "turn": -18 * side, "tilt": 20 * side}),
            # Long, alternating kicks, then one much deeper bend before the last rise.
            (12, {"turn": 3 * side, "shoulder": 1, "elbow": -2, "nod": -6, "tilt": 0}),
            (13.6, {"turn": 20 * side, "shoulder": 16, "elbow": 14, "nod": 15, "tilt": -18 * side}),
            (16.1, {"turn": -12 * side, "shoulder": -22, "elbow": -30, "nod": -10, "tilt": 16 * side}),
            (18.54, {"turn": 7 * side, "shoulder": 20, "elbow": 22, "nod": 16, "tilt": -12 * side}),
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
