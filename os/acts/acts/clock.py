import math
import random

from pai_act.flow import PIXELS, Flow, breathe, burst


def dial(ticks):
    """A warm dial with its quarters marked, and a white hand that jumps on at each tick."""

    def paint(beat, i):
        at = min(ticks, math.floor(beat + 0.25)) * 4 % PIXELS
        if min(abs(i - at), PIXELS - abs(i - at)) <= 1:
            return (1.0, 0.95, 0.9)
        return (0.75, 0.30, 0.0) if i % 8 == 0 else (0.16, 0.06, 0.0)

    return paint


async def clock(robot, size=1.0, speed=1.0):
    """A grandfather clock: it stands stiff and tall, its head swings tick, tock, tick, tock, dead even, and it strikes the hour."""
    side = random.choice((-1, 1))
    ticks, strikes = random.choice(((6, 2), (5, 3)))
    case = {"shoulder": 10, "elbow": 14, "nod": 0}
    body = []
    for n in range(ticks):
        out = case | {"tilt": 21 * side * (-1) ** n}
        body += [(n + 0.8, out), (n + 1, out)]
    beat = ticks + 0.7
    body += [(beat, case | {"tilt": 0}), (beat + 0.6, case | {"tilt": 0})]
    beat += 0.6
    bongs = []
    for _ in range(strikes):  # the hammer falls, and it rings on
        body += [(beat + 0.5, {"nod": -15}), (beat + 1.25, case), (beat + 1.4, case)]
        bongs.append(beat + 0.4)
        beat += 1.4
    light = [(0, dial(ticks))] + [(at, burst("white", 1.2, low=0.12), 0.12) for at in bongs]
    tall = Flow([*body, (beat + 1.6, {})], [*light, (beat + 0.2, breathe("warm", 0.3, 0.6), 0.8)], beat=0.9 / speed, size=size, follow=0.0)
    going = tall.play(robot, "white")
    await tall.at(0.7)
    robot.say("[crisp, steady, slow] Tick. Tock. Tick. Tock.")
    await tall.at(bongs[0])
    robot.say("[deep, resonant] " + "Bong. " * strikes)
    await going
