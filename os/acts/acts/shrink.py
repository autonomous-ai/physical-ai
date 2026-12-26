# Learned from a silent film of 1921, public domain, picture by picture: a small boy with a stone behind his
# back feels who is standing there. He looks up, backs off along the wall and hangs his head. What comes
# after, the hanging and the two looks from the corner, is ours, and so are the two jolts. Times are seconds.
import random

from pai_act.flow import Flow, glow


async def shrink(robot, size=1.0, speed=1.0):
    """Caught, it jerks back and looks up at you from below, flinches twice, turns its face all the way round and down, and only dares two looks from the corner: scolded."""
    side = random.choice((-1, 1))

    def pose(back, high, look, aside):
        """So far back, so high, the face up (17) or down (-17), and turned so far away from them (1 all the way)."""
        return {"shoulder": -back, "elbow": high, "nod": look, "turn": 18 * aside * side, "tilt": 22 * aside * side}

    def blush(beat, pixel):
        """Hardly any light, and that reddish."""
        return 0.24, 0.075, 0.025

    await Flow(
        body=[
            (0.5, pose(-9, 21.5, -8, 0.35)),  # busy with something it should not be
            (1.1, pose(9, 3, 17, -0.75)),  # caught: round to you, eye to eye
            (1.7, pose(6, 3, 16, -0.85)),
            (2.05, pose(19.5, -8, 14, -0.7)),  # a jolt back,
            (2.5, pose(15, -5, 17, -0.8)),
            (3.0, pose(17, -8, 16, -0.75)),
            (3.3, pose(26, -16, 12, -0.6)),  # another
            (4.2, pose(23, -20, 4, 0.7)),  # it cannot look at you: the face goes all the way round,
            (4.7, pose(26, -29, -11, 1)),  # and only then down
            (5.2, pose(21, -26, -13, 0.8)),
            (5.6, pose(26, -30, -12, 1)),
            (6.3, pose(24, -25, 2, -0.1)),  # from the corner, low down, a look at you
            (6.55, pose(25, -26, 1, -0.15)),
            (7.2, pose(26, -30, -12, 0.95)),  # and away
            (7.7, pose(20, -27, -14, 0.8)),
            (8.45, pose(23, -22, 4, -0.4)),  # again: still cross?
            (8.7, pose(22, -21, 5, -0.45)),
            (9.0, pose(27, -27, 0, -0.1)),  # yes! It flinches,
            (9.65, pose(25, -30, -14, 1)),  # and is gone again
            (10.1, pose(18, -27, -15, 0.9)),
            (10.9, pose(8, -12, -12, 0.75)),  # gets up, the head last, still turned away
            (11.7, {}),
        ],
        light=[
            (0, glow("warm", 0.7)),
            (0.9, glow("warm", 0.95), 0.12),
            (1.85, glow("warm", 0.5), 0.12),  # darker with every jolt
            (3.1, glow("warm", 0.28), 0.12),
            (3.7, blush, 0.7),
            (10.5, glow("warm", 0.35), 1.1),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot)
