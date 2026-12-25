import math
import random

from pai_act.flow import PIXELS, Flow, breathe, burst


def ticking(side):
    """The half of the ring it swings to lights up on each tick, then on each tock, and dies away."""

    def paint(beat, i):
        way = side * (-1) ** math.floor(beat + 0.25)
        k = max(0.0, min(1.0, way * 3 * math.sin(2 * math.pi * i / PIXELS))) * math.exp(-1.6 * ((beat + 0.25) % 1))
        return (0.06 + 0.94 * k, 0.025 + 0.80 * k, 0.55 * k)

    return paint


async def clock(robot, size=1.0, speed=1.0):
    """A grandfather clock: it swings like a pendulum, tick, tock, dead even, the light on that side, and strikes the hour."""
    side = random.choice((-1, 1))
    ticks, strikes = random.choice(((6, 2), (5, 3)))
    case = {"shoulder": 6, "elbow": 14, "nod": 2}
    body = []
    for n in range(ticks):
        way = side * (-1) ** n
        body.append((n + 1, case | {"turn": 15 * way, "tilt": 24 * way}))
    beat = ticks + 0.8
    body += [(beat, case | {"turn": 0, "tilt": 0}), (beat + 0.7, case)]
    beat += 0.7
    bongs = []
    for n in range(strikes):  # the hammer falls, and it rings on; each a little softer
        deep = 1 - 0.25 * n
        body += [(beat + 0.7, {"shoulder": 13 * deep, "elbow": -9 * deep, "nod": -16 * deep}), (beat + 1.5, case)]
        bongs.append(beat + 0.6)
        beat += 1.5
    light = [(0, ticking(side))] + [(at, burst("white", 1.3, low=0.04), 0.12) for at in bongs]
    tall = Flow([*body, (beat + 1.6, {})], [*light, (beat + 0.3, breathe("warm", 0.3, 0.6), 0.8)], beat=0.85 / speed, size=size, follow=0.0)
    going = tall.play(robot, "white")
    await tall.at(0.8)
    robot.say("[crisp, wooden, dead even] Tick. Tock. Tick. Tock.")
    await tall.at(bongs[0])
    robot.say("[deep, slow, resonant] " + "Bonggg. " * strikes)
    await going
