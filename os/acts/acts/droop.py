# Learned from: https://mixkit.co/free-stock-video/worried-and-sad-man-with-his-head-down-4701/
# 1.25–6.75 s, @photooles, Mixkit Stock Video Free License.
import random

from pai_act.flow import CURL, Flow, glow


async def droop(robot, size=1.0, speed=1.0):
    """Tries to look up at you, then folds into one side, head hanging low in blue light. Very sad."""
    side = random.choice((-1, 1))
    look = {"shoulder": 6, "elbow": 8, "nod": 9}
    low = CURL | {"shoulder": 7, "turn": 18 * side, "tilt": 11 * side}

    def tear(beat, pixel):
        # One glint slips down the cheek and rests at the bottom of the ring.
        distance = abs((side * pixel) % 32 - min(16, 5 + 4.5 * beat))
        glint = max(0, 1 - distance / 3) ** 2
        return 0.36 * glint, 0.12 + 0.78 * glint, 0.66 + 0.34 * glint

    # He holds the look, drops his forehead into one palm, then leans on it as he comes back up.
    await Flow(
        body=[
            (2.2, look),
            (3.8, look),
            (5.7, low),
            (6.8, low),
            (9, {"turn": 12 * side, "tilt": 9 * side, "shoulder": -4, "elbow": -11, "nod": -7}),
            (10.8, {}),
        ],
        light=[
            (0, glow("warm", 0.45)),
            (0.2, glow("blue", 0.75), 2.2),
            (2.9, tear, 0.5),
            (7, glow("blue", 0.25), 3.8),
        ],
        beat=0.5 / speed,
        size=size,
    ).play(robot, "blue")
