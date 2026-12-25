# Learned from: https://www.pexels.com/video/a-man-giving-high-five-for-the-success-6773761/, seconds 0 to 5, by Kindel Media,
# Pexels licence (free to use). The hand hangs in the air; at 1.6 s he leans away and grins; 0.6 s later all of him is thrown
# into the slap, his head going down behind it; the hands stay together a quarter of a second, spring apart, and he beams on.
import random

from pai_act.flow import Flow, breathe, burst, glow, over, run, twinkle


async def high_five(robot, size=1.0, speed=1.0):
    """Up top! It leans away to wind up, hangs there grinning, and throws all of itself up into the slap, then bounces and beams."""
    side = random.choice((-1, 1))
    ready = {"shoulder": 6, "elbow": 14, "nod": 8, "turn": 6 * side, "tilt": 6 * side}
    away = {"shoulder": -15, "elbow": 2, "nod": 13, "turn": -14 * side, "tilt": -18 * side}
    slap = {"shoulder": 21, "elbow": 14, "nod": 9, "turn": 4 * side, "tilt": 10 * side}
    five = Flow(
        body=[
            (0.7, ready), (1.3, ready),
            (2.1, away), (2.5, away),  # it hangs
            (3.3, slap), (3.6, slap),
            (4.25, {"shoulder": -5, "elbow": 10, "nod": 13, "turn": -5 * side, "tilt": -8 * side}),
            (4.9, {"shoulder": 6, "elbow": 8, "nod": 9, "turn": 0, "tilt": 0, "sway": 10, "throw": 0.7, "side": 0.34, "dip": 4}),
            (6.0, {"shoulder": 4, "elbow": 10, "nod": 8, "sway": 6, "dip": 2}),
            (7.3, {}),
        ],
        light=[
            (0, glow("yellow", 0.45), 0.4),
            (1.4, glow("yellow", 0.12), 0.8),
            (3.12, over(burst("white", 1.1, low=0.0), glow("yellow", 0.6)), 0.06),
            (3.9, over(run("white", 0.9, width=7, back=0.0), glow("yellow", 0.6), twinkle("orange", low=0.0, high=0.9, beats=0.8)), 0.4),
            (5.6, breathe("yellow", 0.35, 0.6, 2), 0.8),
        ],
        beat=1.0 / speed,
        size=size,
        follow=0.25,
    )  # fmt: skip
    going = five.play(robot, "yellow")
    await five.at(0.6)
    robot.say(random.choice(("[excited, cheeky] Up top!", "[excited, cheeky] High five!")))
    await five.at(3.2)
    robot.say("[bursting, delighted] YEAH!")
    await five.at(4.6)
    robot.say("[happy giggle]")
    await going
