import math
import random

from pai_act.flow import Flow, breathe, run


async def wave(robot, size=1.0, speed=1.0):
    """Reaches high with a sunny call and waves from side to side in three sweeping arcs."""
    side = random.choice((-1, 1))
    seen = {"turn": -10 * side, "tilt": 12 * side, "shoulder": 12, "elbow": 18, "nod": 8}

    def sweep(beat, pixel):
        # A bright crest crosses the same way as the wave.
        swing = math.cos(math.pi * beat / 1.85)
        arc = math.tau * pixel / 32 - side * 1.6 * swing
        crest = (0.5 + 0.5 * math.cos(arc)) ** 6
        return 1, 0.38 + 0.58 * crest, 0.55 * crest

    hello = Flow(
        body=[
            (1.6, seen),
            (2.4, seen),
            (4.25, {"turn": 20 * side, "tilt": 15 * side, "shoulder": 20, "elbow": 29, "nod": 4}),
            (6.1, {"turn": -20 * side, "tilt": -14 * side, "shoulder": 13, "elbow": 22, "nod": 1}),
            (7.95, {"turn": 20 * side, "tilt": 15 * side, "shoulder": 19, "elbow": 28, "nod": 5}),
            (9.8, {"turn": -19 * side, "tilt": -14 * side, "shoulder": 13, "elbow": 20, "nod": 1}),
            (11.65, {"turn": 17 * side, "tilt": 12 * side, "shoulder": 17, "elbow": 24, "nod": 6}),
            (13.5, {"turn": -12 * side, "tilt": -10 * side, "shoulder": 10, "elbow": 13, "nod": 2}),
            (15.6, {}),
        ],
        light=[
            (0, run("yellow", 2.4, width=16, back=0.6, way=side)),
            (4.25, sweep, 0.4),
            (13.5, breathe("warm", 0.35, 0.8, 4), 2.1),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = hello.play(robot, "yellow")
    await hello.at(4.25)
    if random.choice((True, False)):
        robot.say("[bright, playful] Yoo-hoo!")
    else:
        robot.say("[cheery] Hey, hey!")
    await going
