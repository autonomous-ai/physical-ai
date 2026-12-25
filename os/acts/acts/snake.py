import random

from pai_act.flow import PIXELS, Flow, breathe, burst, over, run


def scales(beat, i):
    """Bands of green and gold that slide along."""
    k = (i / PIXELS * 4 - beat / 3) % 1
    return (0.45, 0.42, 0.0) if k < 0.35 else (0.0, 0.75, 0.10)


async def snake(robot, size=1.0, speed=1.0):
    """Sinks low, winds slowly from side to side as it rises like a cobra, freezes, then strikes and sways back."""
    side = random.choice((-1, 1))
    low = {"shoulder": -28, "elbow": -30, "nod": 15}
    up = {"shoulder": 14, "elbow": 30, "nod": -12}
    strike = {"shoulder": -2, "elbow": 18, "nod": 16, "turn": 0, "tilt": 0}
    cobra = Flow(
        body=[
            (2, low | {"turn": 6 * side}),
            (5, {"shoulder": -20, "elbow": -16, "nod": 6, "turn": -19 * side, "tilt": -18 * side}),
            (7.6, {"shoulder": -8, "elbow": 2, "nod": 0, "turn": 19 * side, "tilt": 18 * side}),
            (10, {"shoulder": 4, "elbow": 18, "nod": -8, "turn": -17 * side, "tilt": -16 * side}),
            (11.8, up | {"turn": 0, "tilt": 0}),
            (13, up),  # still
            (14.4, strike), (14.9, strike),
            (17, up | {"turn": 9 * side, "tilt": 10 * side, "elbow": 16}),
            (20.5, {}),
        ],
        light=[(0, scales), (11.3, over(run("yellow", 6, back=0.1), run("yellow", 6, back=0.1, way=-1)), 1), (13.8, burst("red", 2.5, low=0.3), 0.2), (16.4, scales, 1), (18.4, breathe("green", 0.2, 0.5), 1.5)],
        beat=0.4 / speed,
        size=size,
        follow=2.2,
    )  # fmt: skip
    going = cobra.play(robot, "green")
    await cobra.at(5)
    robot.say("[whispers, slow] Sssssssss...")
    await cobra.at(13.8)
    robot.say("[sharp] Hsss!")
    await going
