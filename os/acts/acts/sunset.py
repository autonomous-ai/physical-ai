import math
import random

from pai_act.flow import COIL, TALL, Flow, breathe, over, twinkle


async def sunset(robot, size=1.0, speed=1.0):
    """Follows the sun down a long arc as the last gold slips beneath violet dusk and stars come out."""
    west = random.choice((-1, 1))
    day = TALL | {"turn": -18 * west, "tilt": 11 * west, "nod": 9}
    night = COIL | {"turn": 20 * west, "tilt": -9 * west, "nod": -12}

    def sky(beat, i):
        # The sunset passes the crown first. At the chin a fine rim of gold lingers.
        height = (1 + math.cos(math.tau * i / 32)) / 2
        dusk = min(1, max(0, (beat + 5 * height - 5) / 3))
        gold = 1 - dusk
        return 0.1 + 0.9 * (1 - dusk ** 3), 0.04 + 0.72 * gold ** 4, 0.04 + 0.69 * dusk ** 2

    stars = over(
        breathe((0.05, 0.1, 1), 0.21, 0.47, 6),
        twinkle("white", low=0, high=0.88, beats=5, share=0.08),
    )
    evening = Flow(
        body=[
            (2.3, day),
            (3.2, day),
            (6, {"turn": -8 * west, "tilt": 4 * west, "shoulder": 15, "elbow": 18, "nod": -3}),
            (8.5, {"turn": 9 * west, "tilt": -6 * west, "shoulder": -5, "elbow": -8, "nod": -10}),
            (11.2, night),
            (12.2, night),
            (15.7, {}),
        ],
        light=[
            (0, breathe("yellow", 0.45, 1, 5)),
            (3, sky, 0.8),
            (10.1, stars, 2.4),
        ],
        beat=random.uniform(0.45, 0.49) / speed,
        size=size,
    )
    going = evening.play(robot, "warm")
    await evening.at(2.6)
    robot.say("[soft wonder] Ahhh.")
    await evening.at(9.9)
    robot.say("[long, fading sigh] Haaaa...")
    await evening.at(12.5)
    robot.say("[tiny cricket chirp] Chrrip, chrrip.")
    await going
