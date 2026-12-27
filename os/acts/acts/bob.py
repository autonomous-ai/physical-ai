# Learned from: https://mixkit.co/free-stock-video/a-little-cheerful-girl-jumping-on-the-bed-40423/
# 4.65–8.17 s, @edgarfernandez, Mixkit Stock Video Free License.
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def bob(robot, size=1.0, speed=1.0):
    """Bounces up three times, head tipped, the middle one highest, like a little cheer."""
    side = random.choice((-1, 1))
    # Her knees catch her every 1.04 s. One hand up, both up, one last skip across the bed.
    spring = {"shoulder": -5, "elbow": -4, "nod": 1}
    # Let the light crest as the chin arrives, brightest on the big middle lift.
    warm = glow("warm", 0.48)
    gold = glow("yellow", 0.84)
    await Flow(
        body=[
            (0.7, spring | {"turn": 2 * side, "tilt": -2 * side}),
            (1.7, {"shoulder": 10, "elbow": 13, "nod": 7, "turn": -7 * side, "tilt": 13 * side}),
            (2.7, spring | {"turn": -4 * side, "tilt": 6 * side}),
            (3.7, {"shoulder": 11, "elbow": 15, "nod": 11, "turn": 2 * side, "tilt": -5 * side}),
            (4.7, spring | {"turn": 2 * side, "tilt": -3 * side}),
            (5.6, {"shoulder": 7, "elbow": 11, "nod": 6, "turn": -5 * side, "tilt": 10 * side}),
            (6.6, {"shoulder": -3, "elbow": -3, "nod": 3, "turn": -2 * side, "tilt": 4 * side}),
            (7.4, {}),
        ],
        light=[
            (0, warm),
            (0.8, gold, 1),
            (1.8, warm, 1),
            (2.8, glow((1, 0.76, 0.20)), 1),
            (3.8, warm, 1),
            (4.8, gold, 0.9),
            (5.7, warm, 1.1),
        ],
        beat=0.52 / speed,
        size=size,
        follow=0.45,
    ).play(robot, "yellow")
