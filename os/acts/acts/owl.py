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
        open_ = min([1.0] + [abs(beat - at) / 0.45 for at in blinks])
        lit = max(0.05, min(1.0, 2.4 * side - 0.7)) * max(0.0, min(1.0, (open_ * 1.25 - height) / 0.2))
        return (1.0 * lit, 0.50 * lit, 0.0)

    return paint


async def owl(robot, size=1.0, speed=1.0):
    """An owl: it stares to one side without a stir, puffs up to hoot, its head glides right round past you, stares again, then tips over sideways and blinks."""
    side = random.choice((-1, 1))
    perch = {"shoulder": 2, "elbow": 6, "nod": 0}
    tall = {"shoulder": 10, "elbow": 24, "nod": 1}  # puffed up to hoot
    there, here = {"turn": -21 * side, "tilt": -6 * side}, {"turn": 21 * side, "tilt": 6 * side}
    still = random.choice((0.7, 1.1))
    go = 1.9 + still
    back = go + 1.6 + still
    bird = Flow(
        body=[
            (1.0, perch | there), (1.9, tall | there), (go, tall | there),
            (go + 0.6, {"nod": -12, "turn": -2 * side, "tilt": 0}), (go + 1.3, tall | here),  # the chin leads it round
            (back, tall | here),
            (back + 0.9, tall | {"nod": 5, "turn": 4 * side, "tilt": 33 * side}), (back + 2.3, tall | {"nod": 5, "turn": 4 * side, "tilt": 33 * side}),  # at you
            (back + 3.6, {}),
        ],
        light=[(0, eyes([go + 1.9, back + 1.1, back + 2.0]), 0.6)],
        beat=1.0 / speed,
        size=size,
        follow=0.3,
    )  # fmt: skip
    going = bird.play(robot, "orange")
    await bird.at(1.3)
    robot.say("[soft, low, hooting] Hoo... hoo.")
    await bird.at(back + 0.9)
    robot.say("[soft, curious, hooting] Hoo-hoo?")
    await going
