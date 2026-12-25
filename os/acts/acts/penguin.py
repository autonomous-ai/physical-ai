# Learned from: https://commons.wikimedia.org/wiki/File:Ad%C3%A9lie_penguin_(Pygoscelis_adeliae)_in_Antarctica.webm
# Seconds 0.25–7.25, by Lauren Farmer, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
# Adapted the weight shifts, not the footage. A foot every quarter second, the beak level.
# Turn the white chest out at 3 s, spread the flippers at 4.25 s, then show the dark back.
import math
import random

from pai_act.flow import TALL, Flow, glow


async def penguin(robot, size=1.0, speed=1.0):
    """Waddles with a stiff neck, shows its white belly with a squeak, then turns its dark back."""
    side = random.choice((-1, 1))

    def feathers(t, pixel):
        breast = min(1, max(0, (t - 5) / 2), max(0, (13 - t) / 3))
        if abs(pixel - 16) < 2:
            return (1, 0.32, 0)
        if abs(pixel - 16) > 5 + 7 * breast:
            return (0, 0, 0)
        step = math.sin(math.pi * 2 * t) * (side if pixel < 16 else -side)
        return (0.76 + 0.24 * step, 0.82 + 0.18 * step, 1)

    # The ring takes every footfall. The arm rolls its weight over a pair of steps.
    walk = {"sway": 10 * side, "throw": -2.25, "side": 1.25, "dip": 5}
    stride = walk | {"turn": 8 * side, "shoulder": 14, "elbow": 19, "nod": -3}
    front = TALL | {"turn": 0, "tilt": 0, "sway": 0, "dip": 0, "nod": 6}
    march = Flow(
        body=[
            (1.4, stride), (5, stride),
            (6.6, walk | {"turn": 0, "shoulder": 17, "elbow": 22}),
            (8.3, front), (8.9, front),
            (10.2, stride | {"turn": -8 * side}),
            (12.6, {"turn": -17 * side, "sway": 0, "tilt": -12 * side, "dip": 0}),
            (14.4, {}),
        ],
        light=[(0, feathers), (11.3, glow("blue", 0.04), 2.8)],
        beat=random.uniform(0.47, 0.49) / speed, size=size * random.uniform(0.95, 1),
    )
    going = march.play(robot, "white")
    await march.at(1.6)
    robot.say("[tiny, bouncy] Wup, wup, wup!")
    await march.at(8.5)
    if side > 0:
        robot.say("[high, delighted penguin call] Hrronk!")
    else:
        robot.say("[squeaky penguin call] Hnk-hnk!")
    await march.at(10.4)
    robot.say("[tiny, waddling] Wup, wup.")
    await going
