# Learned from: https://mixkit.co/free-stock-video/worried-and-sad-man-with-his-head-down-4701/
# 8.75–15.25 s, @photooles, Mixkit Stock Video Free License.
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def droop(robot, size=1.0, speed=1.0):
    """Loses heart, eyes down first, then the whole arm sinking under the weight of the head."""
    side = random.choice((-1, 1))

    def tear(beat, pixel):
        # One glint slips down the cheek and rests at the bottom of the ring.
        distance = abs((side * pixel) % 32 - min(16, 5 + 3 * beat))
        glint = max(0, 1 - distance / 3) ** 2
        return 0.36 * glint, 0.12 + 0.78 * glint, 0.66 + 0.34 * glint

    # The forehead finds the palm, hangs there, then rolls deeper into it as the shoulders give.
    low = {"nod": -13, "tilt": 15 * side, "turn": 9 * side, "shoulder": 5, "elbow": -24}
    await Flow(
        body=[
            (1.4, {"nod": -7, "tilt": 4 * side}),
            (3.1, {"nod": -10, "tilt": 9 * side, "turn": 4 * side, "shoulder": 0, "elbow": -9}),
            (4.6, {"nod": -11, "tilt": 10 * side, "turn": 5 * side, "shoulder": 1, "elbow": -12}),
            (7.2, low),
            (8.7, low),
            (11, {"nod": -10, "tilt": 11 * side, "turn": 5 * side, "shoulder": 1, "elbow": -12}),
            (13, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.15, glow("blue", 0.67), 2),
            (2.4, tear, 1),
            (8, glow("blue", 0.24), 4.8),
        ],
        beat=0.5 / speed,
        size=size,
        follow=0.3,
    ).play(robot, "blue")
