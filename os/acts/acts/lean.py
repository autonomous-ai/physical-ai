# Learned from a drawn film of 1914, public domain, picture by picture: a long-necked beast is held out a
# treat. Up a little first, then all the way over to it, waiting with its nose nearly on it, a snap, and
# back up tall, pleased. Times are seconds.
import random

from pai_act.flow import Flow, glow


async def lean(robot, size=1.0, speed=1.0):
    """Perks up, then leans far over to you, nose nearly on it, nearer and nearer, draws back to see all of it and leans in again: ooh, what have you got there?"""
    side = random.choice((-1, 1))

    def out(far, high=0.0, over=0.0, **more):
        """So far out towards them (1 all the way), so high above that, the head so far on one side."""
        return {
            "shoulder": 21 * far - 2 * high,
            "elbow": -20 * far + 18 * high,
            "nod": 17 * far + 5 * high,
            "turn": 7 * over * side,
            "tilt": -21 * over * side,
        } | more

    await Flow(
        body=[
            (0.35, {"shoulder": 2, "elbow": 14, "nod": 12, "turn": 7 * side, "tilt": 13 * side}),  # oh?
            (0.45, {"shoulder": 1, "elbow": 13, "nod": 12, "turn": 7 * side, "tilt": 13 * side}),
            (1.4, out(0.8, 0.2, 0.25)),  # all the way over to it
            (2.1, out(0.88, 0.25, 0.6)),
            (2.6, out(1.02, -0.05, 0.75)),  # a step nearer
            (3.2, out(0.98, 0.1, 1)),  # the head laid over: well, well
            (3.8, out(1.13, -0.15, 1.15)),  # nearer still
            (4.15, out(0.93, 0.25, 0.85)),
            (4.55, out(1.1, -0.45, 0.5)),  # got it
            (5.2, out(0.95, -0.1, 0.4)),
            (6.55, {"shoulder": 12, "elbow": 22, "nod": -3, "turn": 5 * side, "tilt": 9 * side}),  # back, to see all of it
            (7.2, {"shoulder": 15, "elbow": 26, "nod": -5, "turn": 7 * side, "tilt": 15 * side}),
            (7.95, {"shoulder": 12, "elbow": 23, "nod": 0, "turn": 3 * side, "tilt": 4 * side}),
            (9.0, out(0.95, 0.1, 0.7)),  # and in again, quick, to the very same spot
            (9.35, out(0.88, 0.3, 0.8)),
            (9.9, out(1.13, -0.2, 1.15)),
            (10.3, out(0.98, 0.1, 0.95)),
            (11.4, {}),
        ],
        light=[
            (0, glow("warm", 0.35)),
            (0.3, glow("warm", 0.8), 0.3),
            (1.3, glow("warm", 1.0), 0.4),
            (5.8, glow("warm", 0.8), 0.5),
            (8.8, glow("warm", 1.0), 0.4),
            (10.4, glow("warm", 0.45), 0.8),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot)
