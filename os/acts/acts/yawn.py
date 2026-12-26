# Learned from a silent film of 1921, public domain, picture by picture, at two thirds of its speed: the keeper of a
# night shelter yawns once behind his hand, his head gets heavy, and then he yawns with all of him. Nodding off at the
# beginning and at the end is ours. Times are seconds.
import random

from pai_act.flow import Flow, fill, glow

VOICE = "yawning, sleepy"


async def yawn(robot, size=1.0, speed=1.0):
    """Its head sinks as its light goes low; then the chin comes up and it yawns, slowly and wide, turned a little away; it sinks back, and nods off."""
    side = random.choice((-1, 1))
    gold = (1, 0.56, 0.14)

    def pose(back, high, look, over):
        """So far back, so high, the face up (17) or down (-17), and the head lying over to one side so far (1 all the way)."""
        return {"shoulder": -back, "elbow": high, "nod": look, "turn": 14 * over * side, "tilt": 20 * over * side}

    await Flow(
        body=[
            (0.9, pose(9, -18, -11, -0.15)),  # heavy
            (1.4, pose(12, -15, 5, 0.1)),  # the chin first
            (2.7, pose(12, 17, 16, 0.55)),  # it opens
            (3.6, pose(10, 28, 17, 0.95)),  # and goes on opening, its head rolling over
            (3.95, pose(7, 25, 4, 0.85)),  # shut, still high
            (4.72, pose(8, -8, -9, 0.3)),
            (6.7, pose(12, -25, -16, -0.35)),  # its head sinks, slowly
            (7.05, pose(10, -17, -5, -0.2)),  # it catches it
            (7.35, pose(11, -19, -8, -0.3)),
            (8.6, pose(13, -30, -17, -0.6)),  # and it is asleep
            (9.0, pose(12, -28, -16, -0.65)),
            (10.2, {}),
        ],
        light=[
            (0, glow("warm", 0.35)),
            (0.1, glow("warm", 0.08), 0.8),
            (1.2, fill(gold, 2.4, level=1, back=0.05), 0.3),
            (3.6, fill(gold, 0.7, level=1, back=0.06, down=True), 0.1),
            (4.4, glow("warm", 0.12), 0.5),
            (5.1, glow("warm", 0.02), 1.6),
            (6.75, glow("warm", 0.15), 0.25),
            (7.4, glow("warm", 0.01), 1.3),
            (9.2, glow("warm", 0.32), 1.1),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot, "warm")
