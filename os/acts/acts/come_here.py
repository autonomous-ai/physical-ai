import math
import random

from pai_act.flow import LEAN, REAR, Flow, breathe


async def come_here(robot, size=1.0, speed=1.0):
    """Reaches towards you, scoops the air back twice, then waits with its head cocked."""
    side = random.choice((-1, 1))
    offer = LEAN | {"turn": 5 * side, "tilt": -8 * side}
    pull = REAR | {"turn": -9 * side, "tilt": 11 * side, "nod": -7}
    wait = {"turn": 0, "shoulder": 8, "elbow": 10, "nod": 10, "tilt": 23 * side}
    peach = (1, 0.34, 0.25)

    def scoop(beat, i):
        # Draw both sides of the ring in under the chin as the arm pulls back.
        front = 8 * (1 - math.cos(math.pi * min(1, beat / 2.6)))
        distance = abs(min(i, 32 - i) - front)
        ribbon = max(0, 1 - distance / 7)
        return 0.54 + 0.46 * ribbon, 0.14 + 0.67 * ribbon, 0.1 + 0.54 * ribbon

    beckon = Flow(
        body=[
            (1.5, offer),
            (2.1, offer),
            (4.7, pull),
            (7.3, offer),
            (9.9, pull),
            (11.9, wait),
            (13.5, wait),
            (15.4, {}),
        ],
        light=[
            (0, breathe(peach, 0.45, 1, 3)),
            (2.1, scoop, 0.4),
            (4.8, breathe(peach, 0.52, 1), 0.8),
            (7.3, scoop, 0.4),
            (10, breathe(peach, 0.42, 1, 4.5), 1.2),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = beckon.play(robot, "pink")
    await beckon.at(1.5)
    robot.say("[whispers, playful] Psst!")
    await beckon.at(4)
    robot.say("[beckoning, softly] C'mere!")
    await beckon.at(12.2)
    robot.say("[hopeful] Hmm?")
    await going
