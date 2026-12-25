# Learned from: https://www.pexels.com/video/a-man-giving-high-five-for-the-success-6773761/, seconds 0 to 5, by Kindel Media,
# Pexels licence (free to use). The hand hangs in the air; at 1.6 s he leans away and grins; 0.6 s later all of him is thrown
# into the slap, his head going down behind it; the hands stay together a quarter of a second, spring apart, and he beams on.
import random

from pai_act.flow import Flow, breathe, burst, glow, over, run, twinkle


async def high_five(robot, size=1.0, speed=1.0):
    """Up top! It leans away to wind up, hangs there grinning, throws all of itself up into the slap, then bounces and beams."""
    side = random.choice((-1, 1))
    ready = {"shoulder": 4, "elbow": 8, "nod": 8, "turn": 8 * side, "tilt": 6 * side}
    away = {"shoulder": -18, "elbow": -20, "nod": 6, "turn": -14 * side, "tilt": -16 * side}
    slap = {"shoulder": 21, "elbow": 24, "nod": 8, "turn": 2 * side, "tilt": 6 * side}
    happy = {"shoulder": 6, "elbow": 10, "nod": 9, "turn": 0, "tilt": 0}
    five = Flow(
        body=[
            (0.7, ready), (1.1, ready),
            (2.2, away), (2.6, away),  # it hangs
            (3.8, slap), (4.1, slap),
            (4.7, happy | {"elbow": -4, "nod": 14}), (5.2, happy | {"elbow": 14, "sway": 10, "throw": 0.7, "side": 0.34}),  # springs back
            (6.2, happy | {"sway": 7}),
            (7.5, {}),
        ],
        light=[
            (0, glow("yellow", 0.45), 0.4),
            (1.2, glow("yellow", 0.06), 1),
            (3.55, over(burst("white", 1.6, low=0.3), glow("yellow", 0.7)), 0.05),
            (4.5, over(run("white", 0.9, width=7, back=0.0), glow("yellow", 0.6), twinkle("orange", low=0.0, high=0.9, beats=0.8)), 0.4),
            (6.3, breathe("yellow", 0.35, 0.6, 2), 0.8),
        ],
        beat=1.0 / speed,
        size=size,
        follow=0.25,
    )  # fmt: skip
    going = five.play(robot, "yellow")
    await five.at(0.6)
    robot.say(random.choice(("[excited, cheeky] Up top!", "[excited, cheeky] High five!")))
    await five.at(3.55)
    robot.say("[bursting, delighted] YEAH!")
    await five.at(5)
    robot.say("[happy giggle]")
    await going
