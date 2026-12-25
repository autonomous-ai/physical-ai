# Learned from: https://www.pexels.com/video/owl-turning-head-12975309/, all of it, by Stephen (Why Steve) Jacobs, Pexels licence
# (free to use). It stares to one side, 2.3 s without a stir; the chin dips and leads the head round to the other side in 1.2 s,
# lowest as it passes you; then it stares again, as still as before. The body never moves.
import math
import random

from pai_act.flow import PIXELS, Flow


def eyes(blinks):
    """Two round amber eyes, left and right; a lid comes down over them and goes up again at each of ``blinks``."""

    def paint(beat, i):
        side = abs(math.sin(2 * math.pi * i / PIXELS))  # 1 at the left and at the right, 0 at the top and the bottom
        height = (1 + math.cos(2 * math.pi * i / PIXELS)) / 2
        open_ = min([1.0] + [abs(beat - at) / 0.7 for at in blinks])
        lit = max(0.05, min(1.0, 2.4 * side - 0.7)) * max(0.0, min(1.0, (open_ * 1.25 - height) / 0.2))
        return (1.0 * lit, 0.50 * lit, 0.0)

    return paint


async def owl(robot, size=1.0, speed=1.0):
    """An owl: it stares to one side without a stir, its head glides right round past you to the other, stares again, and blinks slowly."""
    side = random.choice((-1, 1))
    perch = {"shoulder": 4, "elbow": 14, "nod": 2}
    there, here = {"turn": -21 * side, "tilt": -6 * side}, {"turn": 21 * side, "tilt": 6 * side}
    still = random.choice((1.2, 1.6))
    go = 1.1 + still
    back = go + 1.3 + still
    bird = Flow(
        body=[
            (1.1, perch | there), (go, perch | there),
            (go + 0.6, {"nod": -12, "turn": -2 * side, "tilt": 0}), (go + 1.3, perch | here),  # the chin leads it round
            (back, perch | here),
            (back + 0.9, perch | {"turn": 6 * side, "tilt": 26 * side}), (back + 1.7, perch | {"turn": 6 * side, "tilt": 26 * side}),  # at you
            (back + 2.9, {}),
        ],
        light=[(0, eyes([go + 1.9, back + 1.2]), 0.6)],
        beat=1.0 / speed,
        size=size,
        follow=0.3,
    )  # fmt: skip
    going = bird.play(robot, "orange")
    await bird.at(1.2)
    robot.say("[soft, low, hooting] Hoo... hoo.")
    await bird.at(back + 0.9)
    robot.say("[soft, curious, hooting] Hoo-hoo?")
    await going
