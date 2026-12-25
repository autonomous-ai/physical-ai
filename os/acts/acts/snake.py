import random

from pai_act.flow import COIL, PIXELS, Flow, breathe, burst, over


def scales(beat, i):
    """Bright green bands with dark between them that slide along, as a snake winds by."""
    k = (i / PIXELS * 4 - beat / 2.5) % 1
    return (0.0, 1.0, 0.05) if k < 0.4 else (0.10, 0.09, 0.0) if k < 0.5 or k > 0.9 else (0.0, 0.07, 0.0)


async def snake(robot, size=1.0, speed=1.0):
    """Winds along low from side to side, rears up swaying like a cobra, freezes with its eyes on you, and strikes with a hiss."""
    side = random.choice((-1, 1))
    rear = {"shoulder": -20, "elbow": 2, "nod": -8, "turn": 0, "tilt": 0}
    strike = {"shoulder": 19, "elbow": -9, "nod": 12, "turn": 0, "tilt": 0}
    cobra = Flow(
        body=[
            (2, COIL | {"turn": -20 * side, "tilt": 18 * side}),
            (4.4, COIL | {"turn": 20 * side, "tilt": -18 * side}),
            (6.6, COIL | {"turn": -14 * side, "tilt": 16 * side, "elbow": -22}),
            (9, rear | {"sway": 8, "throw": 0.8, "side": 1.6}),
            (11.6, rear | {"sway": 6}),
            (12.4, rear | {"sway": 0}), (14.4, rear),  # still
            (16.4, strike), (17.2, strike),
            (20, rear | {"tilt": 10 * side, "nod": 0}),
            (22.5, {}),
        ],
        light=[
            (0, scales),
            (12.4, breathe("green", 0.05, 0.10, 4), 1.2),
            (15.3, over(burst("white", 2.2, low=0.0, start=16), burst("green", 4, low=0.2, start=16)), 0.2),
            (19, scales, 1.5),
        ],
        beat=0.4 / speed,
        size=size,
        follow=1.2,
    )  # fmt: skip
    going = cobra.play(robot, "green")
    await cobra.at(4.6)
    robot.say("[whispers, slow, sliding] Ssssssss...")
    await cobra.at(15.3)
    robot.say("[sharp, sudden, loud] HSSSSS!")
    await going
