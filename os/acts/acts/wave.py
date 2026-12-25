import math
import random

from pai_act.flow import Flow, breathe, run


async def wave(robot, size=1.0, speed=1.0):
    """Lights up at the sight of you and waves high on a bright call, the last wave just a little flick."""
    side = random.choice((-1, 1))
    seen = {"turn": 10 * side, "tilt": -10 * side, "shoulder": 9, "elbow": 10, "nod": 7}

    def sweep(beat, pixel):
        # A band of white runs from rim to rim through a sea of turquoise.
        swing = math.cos(math.pi * beat / 1.9)
        arc = math.tau * pixel / 32 + side * 1.9 * swing
        crest = (0.5 + 0.5 * math.cos(arc)) ** 4
        return crest, 0.24 + 0.76 * crest, 0.42 + 0.58 * crest

    hello = Flow(
        body=[
            (1.4, seen),
            (2.2, seen),
            (4.1, {"turn": -12 * side, "tilt": -9 * side, "shoulder": 13, "elbow": 15, "nod": 3}),
            (6, {"turn": 21 * side, "tilt": 19 * side, "shoulder": 23, "elbow": 31, "nod": 11}),
            (7.9, {"turn": -19 * side, "tilt": -17 * side, "shoulder": 11, "elbow": 12, "nod": 0}),
            (9.8, {"turn": 14 * side, "tilt": 12 * side, "shoulder": 17, "elbow": 21, "nod": 7}),
            (11.7, {"turn": -10 * side, "tilt": -10 * side, "shoulder": 8, "elbow": 9, "nod": 1}),
            (12.9, {"turn": 6 * side, "tilt": 9 * side, "shoulder": 11, "elbow": 13, "nod": 4}),
            (15, {}),
        ],
        light=[
            (0, run("yellow", 2.4, width=16, back=0.6, way=side)),
            (4.1, sweep, 1.65),
            (12.4, breathe("warm", 0.35, 0.8, 4), 2.6),
        ],
        beat=random.uniform(0.47, 0.50) / speed,
        size=size,
    )
    going = hello.play(robot, "cyan")
    await hello.at(6)
    if random.choice((True, False)):
        robot.say("[bright, playful] Yoo-hoo!")
    else:
        robot.say("[cheery] Hey, hey!")
    await going
