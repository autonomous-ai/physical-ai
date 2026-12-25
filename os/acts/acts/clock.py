import math
import random

from pai_act.flow import PIXELS, Flow, breathe, burst


def dial(ticks):
    """One bright dot that steps on at each tick and leaves the hours behind it lit; a dark dial before it."""

    def paint(beat, i):
        at = min(ticks, math.floor(beat + 0.2)) * PIXELS // ticks
        if min(abs(i - at % PIXELS), PIXELS - abs(i - at % PIXELS)) <= 1:
            return (1.0, 0.92, 0.8)
        return (0.55, 0.24, 0.0) if i < at else (0.07, 0.03, 0.0)

    return paint


async def clock(robot, size=1.0, speed=1.0):
    """A grandfather clock: it swings like a pendulum, tick, tock, dead even, while a light goes round its dial, and strikes the hour."""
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
    for _ in range(strikes):  # the hammer falls, and it rings on
        body += [(beat + 0.7, {"shoulder": 13, "elbow": -9, "nod": -15}), (beat + 1.5, case)]
        bongs.append(beat + 0.6)
        beat += 1.5
    light = [(0, dial(ticks))] + [(at, burst("white", 1.6, low=0.10), 0.12) for at in bongs]
    tall = Flow([*body, (beat + 1.6, {})], [*light, (beat + 0.3, breathe("warm", 0.3, 0.6), 0.8)], beat=0.85 / speed, size=size, follow=0.0)
    going = tall.play(robot, "white")
    await tall.at(0.8)
    robot.say("[crisp, wooden, dead even] Tick. Tock. Tick. Tock.")
    await tall.at(bongs[0])
    robot.say("[deep, slow, resonant] " + "Bonggg. " * strikes)
    await going
