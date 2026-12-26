# Learned from a silent film of 1921, public domain, picture by picture, at two thirds of its speed: a man comes home
# and nobody is there. He stands a moment, and goes down on the step. The breath he takes is made large here, and the
# last small one is ours. Times are seconds.
import random

from pai_act.flow import Flow, fill, glow

VOICE = "sighs"


async def sigh(robot, size=1.0, speed=1.0):
    """Breathes out, draws one long breath up to its full height, holds it, and lets all of it go, its head sinking over to one side; a last small breath, and it is over."""
    side = random.choice((-1, 1))
    pearl = (1, 0.93, 0.81)

    def pose(air, over, look=5):
        """So full of air (0 empty, 1 full), its head resting so far to one side (1 all the way); the face hardly moves by itself."""
        return {
            "shoulder": -20 + 26 * air,
            "elbow": -30 + 59 * air,
            "nod": look,
            "turn": 15 * over * side,
            "tilt": 24 * over * side,
        }

    await Flow(
        body=[
            (0.8, pose(0.02, 0.05, -5)),  # out,
            (2.2, pose(0.95, 0.3, 6)),  # and one long breath in
            (2.7, pose(1, 0.45, 8)),  # held
            (3.05, pose(0.93, 0.5, 6)),
            (4.95, pose(0.03, 0.95, -2)),  # and all of it goes out, slowly
            (5.45, pose(0, 1.02, -2)),
            (6.3, pose(0.5, 0.75, 5)),  # a last small one
            (7.3, pose(0, 1.05, -3)),
            (8.6, {}),
        ],
        light=[
            (0, glow(pearl, 0.3)),
            (0.1, glow(pearl, 0.12), 0.6),
            (0.8, fill(pearl, 1.6, level=0.8, back=0.12), 0.2),
            (3.1, fill(pearl, 2.3, level=0.8, back=0.08, down=True), 0.1),
            (5.4, glow(pearl, 0.25), 0.7),
            (6.3, glow(pearl, 0.08), 0.8),
            (7.5, glow(pearl, 0.3), 1),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot, "white")
