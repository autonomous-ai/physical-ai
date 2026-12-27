# Learned from: https://commons.wikimedia.org/wiki/File:The_Gallopin%27_Gaucho_%281928%29.webm, seconds 92.5 to 107, by Walt Disney and Ub Iwerks, public domain in the US
# Silent. Three frames at 8 fps per step. Walk in twos, drop at 14, rebound
# twice, pivot at 22, trade quick kicks under the long sweep, close at 36.
import math
import random

from pai_act.flow import Flow, burst, glow, over


NEEDS = ("body", "light")


def partners(side, close=False):
    # Two fans, one scarlet and one gold. On each step one leads and the other follows.
    def paint(beat, pixel):
        step = math.cos(math.pi * beat)
        reach = 0.65 if close else 1.65
        swing = 0.8 * math.sin(math.pi * beat / 2)
        angle = side * math.tau * pixel / 32 - swing
        red = (0.72 + 0.28 * step) * max(0, math.cos(angle - reach)) ** 3
        gold = (0.72 - 0.28 * step) * max(0, math.cos(angle + reach)) ** 3
        return 0.28 + red + gold, 0.8 * gold, 0.08 * red + 0.14 * gold

    return paint


async def dance_tango(robot, size=1.0, speed=1.0):
    """A tango, a dance in scarlet and gold: striding cheek to cheek, dipping deep and sweeping up into a turn."""
    side = random.choice((-1, 1))
    together = partners(side, close=True)
    apart = partners(side)
    crimson = glow((0.68, 0.012, 0.045))
    # Shorten the strides at faster tempos so that the arm can keep the beat.
    beat = max(0.21, min(0.385, 0.375 / speed))
    # The head swings back on every other step. Allow for the motor reversing
    # as well as its top speed when the steps get closer together.
    sway = side * min(1, beat / 0.375)
    # The foot leads. The arm traces a slower arc over the two steps of each sway.
    dance = Flow(
        body=[
            (1.6, {"turn": -7 * side, "shoulder": -10, "elbow": -11, "nod": 7, "sway": 7 * sway, "side": 2, "dip": 2}),
            (4, {"turn": 0, "shoulder": 13, "elbow": 15, "nod": 12, "sway": 12 * sway}),
            (7, {"shoulder": -12, "elbow": -14, "nod": -7}),
            (10, {"shoulder": 15, "elbow": 18, "nod": 11}),
            (11.5, {"sway": 7 * sway, "dip": 0, "elbow": 21, "nod": 15}),
            (14.8, {"turn": 18 * side, "shoulder": -22, "elbow": -29, "nod": 10, "sway": 0}),
            (15.6, {"nod": 4}),
            (17.2, {"turn": 4 * side, "shoulder": -7, "elbow": -10, "nod": -6}),
            (18.6, {"turn": -12 * side, "shoulder": -17, "elbow": -23, "nod": 5}),
            (20.5, {"turn": -19 * side, "shoulder": 5, "elbow": 1, "nod": 12}),
            (22.8, {"turn": 16 * side, "shoulder": 19, "elbow": 24, "nod": -7}),
            (25, {"turn": 0, "shoulder": 10, "elbow": 14, "nod": 9, "sway": 13 * sway, "dip": 2.6}),
            (28, {"shoulder": -17, "elbow": -13, "nod": -10}),
            (31, {"shoulder": 11, "elbow": 13, "nod": 8}),
            (33.5, {"turn": -14 * side, "shoulder": 22, "elbow": 29, "nod": 14, "sway": 0, "dip": 0}),
            (36.2, {"turn": 20 * side, "shoulder": 16, "elbow": -9, "nod": 15}),
            (36.7, {"turn": 20 * side}),
            (38, {}),
        ],
        light=[
            (0, together), (9, apart, 2),
            (12, glow((1, 0.015, 0.035)), 2.5),
            (15.5, together, 1.5),
            (21.5, over(burst("warm", 2), apart), 0.6),
            (24, apart, 1),
            (29.5, crimson, 1.5),
            (32.6, glow((0.72, 0.03, 0.17)), 0.8),
            (34.4, crimson, 1.6),
            (36, glow("warm", 0.35), 2),
        ],
        beat=beat, size=min(size, beat / 0.37),
    )
    await dance.play(robot, "red")
