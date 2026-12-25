import random

from pai_act.flow import COIL, PIXELS, Flow, breathe, burst, over


def scales(beat, i):
    """Bands of green and gold that slide along."""
    k = (i / PIXELS * 4 - beat / 2.5) % 1
    return (0.55, 0.50, 0.0) if k < 0.35 else (0.0, 0.65, 0.08)


async def snake(robot, size=1.0, speed=1.0):
    """Lies coiled and low, winds slowly from side to side, rears up swaying like a cobra, freezes, and strikes at you with a hiss."""
    side = random.choice((-1, 1))
    rear = {"shoulder": -14, "elbow": 16, "nod": -14}
    strike = {"shoulder": 10, "elbow": 0, "nod": 6, "turn": 0, "tilt": 0}
    cobra = Flow(
        body=[
            (2, COIL | {"turn": -18 * side, "tilt": 20 * side}),
            (4.4, COIL | {"turn": 18 * side, "tilt": -20 * side}),
            (6.8, COIL | {"turn": -16 * side, "tilt": 18 * side, "elbow": -20}),
            (9.6, rear | {"turn": 0, "tilt": 0, "sway": 9, "throw": 0.6, "side": 2}),
            (13, rear | {"sway": 7}),
            (14, rear | {"sway": 0}), (15.4, rear),  # still
            (16.8, strike), (17.2, strike),
            (19, rear | {"tilt": 8 * side}),
            (21.5, {}),
        ],
        light=[
            (0, scales),
            (15.6, over(burst("white", 1.6, low=0.0, start=16), scales), 0.2),
            (19, breathe("green", 0.2, 0.5), 2),
        ],
        beat=0.4 / speed,
        size=size,
        follow=1.6,
    )  # fmt: skip
    going = cobra.play(robot, "green")
    await cobra.at(5)
    robot.say("[whispers, slow] Ssssssssss...")
    await cobra.at(15.6)
    robot.say("[sharp, sudden] HSSS!")
    await going
