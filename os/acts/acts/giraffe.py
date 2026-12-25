# Learned from: https://commons.wikimedia.org/wiki/File:Giraffe_eating_leaves.webm, seconds 6.5 to 14.25, by Lennart Hessel, CC BY 3.0
import math
import random

from pai_act.flow import TALL, Flow, breathe


async def giraffe(robot, size=1.0, speed=1.0):
    """Browses with its neck stretched sideways, pulls a leaf free and chews high above the branches."""
    side = random.choice((-1, 1))
    browse = {"turn": 19 * side, "tilt": -8 * side, "shoulder": 17, "elbow": -17, "nod": 5}
    # The neck lifts back from the tree on beats 4.5–7.5. The muzzle stays level at the top.
    tall = TALL | {"turn": 3 * side, "tilt": 0, "nod": 9}
    roll = min(7, 12 / (size * speed)) * side
    bite = {"turn": 9 * side, "tilt": -roll, "nod": -4}
    chew = {"turn": 0, "tilt": roll, "nod": 7}

    def patches(beat, i):
        # Gold and chestnut stay put. A mouthful of green shrinks with each chew.
        leaf = min(1, max(0, (beat - 4) * 2), max(0, (13 - beat) / 5))
        if abs(i - 16) < 4 * leaf:
            return 0.12, leaf, 0.03
        if i % 8 < 3:
            return 0.22, 0.07, 0.01
        return 0.85 + 0.15 * math.cos(math.pi * beat), 0.65, 0.03

    neck = Flow(
        body=[
            (1.8, browse),
            (3.3, {"turn": 14 * side, "tilt": -2 * side, "nod": -6}),
            (4.4, browse),
            (7.4, tall),
            (8, tall),
            (9, bite),
            (10, chew),
            (11, bite),
            (12, chew),
            (13, bite),
            (13.8, chew),
            (15.4, {}),
        ],
        light=[
            (0, patches),
            (13.5, breathe("warm", 0.4, 0.84), 2),
        ],
        beat=0.5 / speed,
        size=size * random.uniform(0.98, 1.02),
    )
    going = neck.play(robot, "yellow")
    await neck.at(4.4)
    robot.say("[tiny, crisp] Pluck!")
    await neck.at(7.5)
    robot.say("[curious, high] Oooh!")
    await neck.at(9)
    robot.say("[chewing, contented] Munch... munch... munch.")
    await going
