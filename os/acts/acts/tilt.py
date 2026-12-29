import math
import random

from pai_act.flow import Flow, glow


async def tilt(robot, size=1.0, speed=1.0):
    """Cocks its head to one side, holds it, leans a little nearer and cocks it more: listening, not quite sure."""
    side = random.choice((-1, 1))
    roll = 12 / max(1, size) * side  # the head's roll goes no further on a big one
    cocked = {"tilt": 0.62 * roll, "turn": 4 * side, "shoulder": 5, "elbow": 3, "nod": 7}
    nearer = cocked | {"shoulder": 17, "elbow": 8, "nod": 9}
    more = nearer | {"tilt": roll, "turn": 7 * side, "shoulder": 18, "nod": 7}

    # The light gathers on the side it cocks its head to, as an ear pricked up.
    def ear(level, wide):
        def paint(beat, pixel):
            near = (1 + math.cos(math.tau * (pixel + 6 * side) / 32)) / 2
            lit = level * (0.06 + 0.94 * near**wide)
            return lit, 0.74 * lit, 0.36 * lit
        return paint

    await Flow(
        body=[
            (0.7, {"elbow": 4, "nod": 6}), (1.2, {"elbow": 4, "nod": 6}),
            (2.1, cocked), (5, cocked),
            (6.6, nearer), (8.2, nearer),
            (8.9, more), (11.8, more),
            (13.6, {}),
        ],
        light=[
            (0, glow("warm", 0.32)),
            (0.1, glow("warm", 0.55), 0.6),
            (1.2, ear(0.65, 1.5), 0.9),
            (5, ear(0.85, 2.2), 1.6),
            (8.2, ear(1, 3.5), 0.7),
            (11.8, glow("warm", 0.32), 1.8),
        ],
        beat=random.uniform(0.48, 0.52) / min(speed, 1.35), size=min(size, 1.2), follow=0.3,
    ).play(robot)
