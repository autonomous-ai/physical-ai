# Learned from: https://mixkit.co/free-stock-video/man-clapping-his-hands-in-approval-on-a-green-background-43835/
# 2.5–8.5 s, Mixkit, Mixkit Stock Video Free License.
import math
import random

from pai_act.flow import CHIN_UP, Flow, glow, over, twinkle


async def well_done(robot, size=1.0, speed=1.0):
    """Applauds with two hands of light, then throws them high in a shower of gold."""
    side = random.choice((-1, 1))
    clap = {"turn": -12 * side, "tilt": 11 * side, "shoulder": 12, "elbow": 6, "nod": 8, "dip": 8, "sway": 8}
    crown = CHIN_UP | {"turn": 8 * side, "tilt": -14 * side, "dip": 0, "sway": 0}

    def palms(beat, pixel):
        # The wrists meet every .32 s. Take every other clap, hands together on the dip.
        gap = (1 + math.cos(2 * math.pi * beat)) / 2
        hand = math.exp(-((abs(pixel - 16) - 10 * gap) / 4) ** 2)
        gold = max(hand, (1 - gap) ** 3)
        return 0.2 + 0.8 * gold, 0.08 + 0.59 * gold, 0.07 * gold

    praise = Flow(
        body=[
            (1.4, clap),
            (4, {"turn": 8 * side, "tilt": -10 * side, "nod": -6, "elbow": -4}),
            (6, clap),
            (6.6, {"shoulder": 4, "elbow": 4, "nod": -4, "sway": 0, "dip": 0}),
            (7.8, crown),
            (8.2, crown),
            (9.6, {}),
        ],
        light=[
            (0, palms),
            (6.6, glow("orange"), 0.6),
            (7.2, over(glow((1, 0.75, 0.08)), twinkle("white", high=1, beats=0.95)), 0.6),
            (8.5, glow("warm", 0.4), 1.1),
        ],
        beat=random.uniform(0.63, 0.65) / speed,
        size=size * random.uniform(0.94, 1.04),
    )
    going = praise.play(robot, "yellow")
    if random.choice((True, False)):
        await praise.at(2.5)
        robot.say("[impressed] Ooh!")
    await praise.at(8)
    robot.say("[proud] Bravo!")
    await going
