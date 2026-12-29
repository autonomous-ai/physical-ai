import math
import random

from pai_act.flow import Flow, burst, glow, over, twinkle


async def delight(robot, size=1.0, speed=1.0):
    """Gasps, springs up tall and bounces from side to side up there in a sparkle of gold: delighted."""
    side = random.choice((-1, 1))

    def up(way):
        way *= random.uniform(0.9, 1.0) * side
        return {"turn": 17 * way, "tilt": 11 * way, "shoulder": 16, "elbow": 26, "nod": 16}

    down = {"turn": 0, "tilt": 0, "shoulder": 8, "elbow": 13, "nod": 6}

    # Gold flares at the top of each bounce and sinks at its foot.
    def bounce(beat, pixel):
        level = 0.62 + 0.38 * math.cos(math.tau * beat / 1.8)
        return level, 0.7 * level, 0.08 * level

    await Flow(
        body=[
            (1, {"shoulder": -5, "elbow": -8, "nod": -5}),
            (2.6, up(1)), (3.5, down), (4.4, up(-1)), (5.3, down), (6.2, up(1)), (7.1, down), (8, up(-1)),
            (9.2, {"turn": 0, "tilt": 0, "shoulder": 14, "elbow": 28, "nod": 17}),
            (10.4, {"turn": 0, "tilt": 0, "shoulder": 14, "elbow": 28, "nod": 17}),
            (12.2, {}),
        ],
        light=[
            (0, glow("warm", 0.3)),
            (0.05, glow("warm", 0.1), 0.95),
            (1, burst("yellow", 2, low=0.5), 0.3),
            (2.6, bounce, 0.4),
            (8, over(glow("yellow", 0.9), twinkle("white", beats=1.8)), 1.2),
            (10.4, glow("warm", 0.3), 1.8),
        ],
        beat=random.uniform(0.43, 0.46) / min(speed, 1.3), size=size, follow=0.45,
    ).play(robot)
