# Learned from: https://mixkit.co/free-stock-video/charismatic-woman-from-the-front-waving-her-hands-43810/
# 0.25–7.75 s, by @mixkit, Mixkit Stock Video Free License. Silent, 8 frames/s.
# Half-second beats. Wrists lift (2), dip (3), fly above the head (4.5) and stay high
# as the face sweeps left and right (4.5–7). A much smaller flutter follows at cheek height (10–14).
import math
import random

from pai_act.flow import Flow, breathe, burst, over, run


async def wave(robot, size=1.0, speed=1.0):
    """Lifts twice, waves high with a call and finishes with a flurry of little waves at cheek height."""
    side = random.choice((-1, 1))

    def hands(beat, pixel):
        # Two fans of light open and close where the hands would be.
        fingers = 0.5 + 0.5 * math.cos(math.tau * beat)
        fan = abs(math.sin(math.tau * pixel / 32)) ** (2 + 9 * fingers)
        return 0.42 + 0.58 * fan, 0.08 + 0.85 * fan, 0.05 + 0.56 * fan

    hello = Flow(
        body=[
            (0.65, {"shoulder": -4, "elbow": -5, "nod": 5, "tilt": -5 * side}),
            (2.25, {"shoulder": 12, "elbow": 15, "nod": 2, "sway": 5, "tilt": 0}),
            (3.1, {"shoulder": 7, "elbow": 8, "sway": 0}),
            (4.6, {"turn": 14 * side, "tilt": 15 * side, "shoulder": 23, "elbow": 31, "nod": 8}),
            (5, {"nod": 7}),
            (6.55, {"turn": -17 * side, "tilt": -17 * side, "shoulder": 18, "elbow": 29, "nod": 3}),
            (7.8, {"turn": 0, "tilt": 5 * side, "shoulder": 21, "elbow": 30, "nod": 6}),
            (9.9, {"turn": 10 * side, "tilt": 9 * side, "shoulder": 5, "elbow": 4, "nod": 0}),
            (11.8, {"turn": 0, "tilt": 0, "shoulder": 11, "elbow": 13, "nod": 7, "sway": 10, "dip": 3}),
            (13.1, {"shoulder": 9, "elbow": 11, "sway": 7}),
            (14.7, {}),
        ],
        light=[
            (0, breathe("warm", 0.4, 1, 4)),
            (1.5, hands, 0.65),
            (4.35, over(burst("white", 1.9), run("yellow", 1.7, width=18, back=0.42, way=side)), 0.25),
            (7, hands, 1.4),
            (13, breathe("warm", 0.32, 0.66), 1.8),
        ],
        beat=random.uniform(0.48, 0.51) / speed,
        size=size,
    )
    going = hello.play(robot, "yellow")
    await hello.at(4.6)
    if random.choice((True, False)):
        robot.say("[bright, playful] Yoo-hoo!")
    else:
        robot.say("[cheery] Hiiii!")
    await hello.at(11.8)
    robot.say("[giggles] Hee-hee!")
    await going
