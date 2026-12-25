import math
import random

from pai_act.flow import Flow, TALL, fill, glow


async def lighthouse(robot, size=1.0, speed=1.0):
    """Stands tall in the dark and sweeps one narrow white beam across the sea, sounding a foghorn as it passes."""
    side = random.choice((-1, 1))
    tower = TALL | {"turn": -21 * side, "tilt": 9 * side, "nod": -13}

    def lens(beat, pixel):
        # The lens crosses the ring once, pointing straight ahead at the midpoint.
        t = min(1, beat / 6)
        centre = side * 10 * math.cos(math.pi * t)
        distance = abs((pixel - centre + 16) % 32 - 16)
        width = 4 + 9 * math.sin(math.pi * t) ** 24
        beam = math.exp(-((distance / width) ** 4))
        return beam, beam, 0.06 + 0.94 * beam

    beacon = Flow(
        body=[
            (1, {"turn": -6 * side, "shoulder": -2, "elbow": -5, "nod": -6}),
            (3.5, tower),
            (5, tower),
            (11, tower | {"turn": 21 * side, "tilt": -9 * side}),
            (12, {"turn": 21 * side}),
            (15, {}),
        ],
        light=[
            (0, fill("blue", 3, level=0.6, back=0.2)),
            (3, glow("blue", 0.04), 1.2),
            (5, lens, 0.4),
            (11.8, glow("blue", 0.12), 1.1),
            (13.4, glow("warm", 0.38), 1.6),
        ],
        beat=random.uniform(0.46, 0.5) / speed,
        size=size * random.uniform(0.96, 1.04),
    )
    going = beacon.play(robot, "white")
    await beacon.at(8)
    if random.choice((True, False)):
        robot.say("[deep, resonant foghorn] Bwoooooom.")
    else:
        robot.say("[low, sustained foghorn] Hoooooonk.")
    await going
