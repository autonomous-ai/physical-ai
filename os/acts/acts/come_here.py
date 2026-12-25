import math
import random

from pai_act.flow import Flow, breathe, burst


async def come_here(robot, size=1.0, speed=1.0):
    """Leans out, beckons twice with a curl of the chin and waits with its head tipped to one side."""
    side = random.choice((-1, 1))
    offer = {"turn": 11 * side, "shoulder": 19, "elbow": 9, "nod": 11, "tilt": -9 * side}
    curl = {"turn": 7 * side, "shoulder": 14, "elbow": -3, "nod": -15, "tilt": 3 * side}
    pull = {"turn": -8 * side, "shoulder": -12, "elbow": 10, "nod": 6, "tilt": 11 * side}

    def draw_in(beat, i):
        # Two white ribbons sweep up from the chin and meet on the inward pull.
        travel = 8 * (1 - math.cos(math.pi * min(1, beat / 2)))
        light = max(0, 1 - abs(abs(i - 16) - travel) / 6)
        return 0.88, 0.18 + 0.7 * light, 0.26 + 0.64 * light

    beckon = Flow(
        body=[
            (1.6, offer),
            (2.3, offer),
            (3.5, curl),
            (5, pull),
            (6.8, offer),
            (8, curl),
            (9.5, pull),
            (11, {"turn": 0, "shoulder": 4, "elbow": 8, "nod": 11, "tilt": 21 * side}),
            (12, {"nod": 11}),
            (13.8, {}),
        ],
        light=[
            (0, breathe("pink", 0.38, 1)),
            (2.5, draw_in, 0.4),
            (4.6, burst("warm", 2, low=0.45), 0.3),
            (5.4, breathe("pink", 0.55, 1), 1),
            (7, draw_in, 0.4),
            (9.1, burst("warm", 2, low=0.45), 0.3),
            (10, breathe("warm", 0.4, 1), 1),
        ],
        beat=random.uniform(0.46, 0.5) / speed,
        size=size,
    )
    going = beckon.play(robot, "pink")
    await beckon.at(1)
    if going.done():
        return
    robot.say("[whispers, playful] Psst!")
    await beckon.at(3.2)
    if going.done():
        return
    robot.say("[beckoning, softly] C'mere!")
    await beckon.at(10.6)
    if going.done():
        return
    robot.say("[hopeful] Hmm?")
    await going
