import math
import random

from pai_act.flow import Flow, PIXELS, breathe, burst, glow


def hand(ticks):
    """A bright hand that jumps on a tick at a time over a pale dial, its quarters marked."""

    def paint(beat, i):
        at = min(ticks, math.floor(beat + 0.12)) * 4 % PIXELS
        near = min(abs(i - at), PIXELS - abs(i - at))
        if near <= 1:
            return (1.0, 0.88, 0.72)
        return (0.7, 0.22, 0.0) if i % 8 == 0 else (0.0, 0.05, 0.28)

    return paint


async def clock(robot, size=1.0, speed=1.0):
    """A pendulum clock: it swings stiffly from side to side, tick, tock, a hand of light going round, then strikes."""
    side = random.choice((-1, 1))
    ticks = random.choice((6, 8))
    out = {"shoulder": 10, "elbow": 20, "nod": 4}
    body = [(1, {"shoulder": 6, "elbow": 14, "nod": 4} | {"turn": 9 * side, "tilt": 15 * side})]
    for n in range(1, ticks):
        side = -side
        body += [(n + 0.2, body[-1][1]), (n + 1, out | {"turn": 9 * side, "tilt": 15 * side})]
    body += [
        (ticks + 1, out | {"turn": 0, "tilt": 0}), (ticks + 1.7, out | {"turn": 0, "tilt": 0}),
        (ticks + 2.4, {"nod": -13}), (ticks + 3.5, out), (ticks + 4.2, {"nod": -13}), (ticks + 5.4, out), (ticks + 7, {}),
    ]  # fmt: skip
    light = [
        (0, hand(ticks)),
        (ticks + 2.2, burst("yellow", 1.6, low=0.4), 0.2),
        (ticks + 4, burst("yellow", 2.4, low=0.4), 0.2),
        (ticks + 5.6, breathe("warm", 0.4, 0.7), 1.2),
    ]
    tall = Flow(body, light, beat=0.62 / speed, size=size, follow=0.35)
    going = tall.play(robot, "white")
    await tall.at(1)
    robot.say("[crisp, steady] Tick. Tock. Tick. Tock.")
    await tall.at(ticks + 2.2)
    robot.say("[deep, resonant] Bong. Bong.")
    await going
