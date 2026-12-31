# Drawn by eye: a clear, kind no. Only the turn moves, as quick as its motor goes: the arm stands still and the face stays level.
import math
import random

from pai_act.flow import Flow, glow

RED = (1.0, 0.16, 0.0)


async def headshake(robot, size=1.0, speed=1.0):
    """Shakes its head at you, wide and quick, four turns that die out, then stops dead, its face on you: a clear, kind no."""
    side = random.choice((-1, 1))
    # Each turn: the beat it gets there, and how far.
    turns = [(0.46, 20), (1.15, -19.5), (1.82, 17), (2.41, -11), (2.8, 0)]
    turns = [(at, way * side * random.uniform(0.97, 1.0)) for at, way in turns]
    body, before = [], (0.0, 0.0)
    for at, way in turns:
        since, was = before
        if since:
            # One even speed from side to side and a sharp turn back: a smooth swing is a sway.
            body += [(since + k * (at - since), {"turn": was + share * (way - was)}) for k, share in ((0.25, 0.2), (0.75, 0.8))]
        body.append((at, {"turn": way}))
        before = (at, way)

    def shaking(beat, i):
        # The bright side goes over with the head, and dies out with its turns.
        for (a, x), (b, y) in zip([(0.0, 0.0), *turns], turns):
            if beat < b:
                now = (x + (y - x) * (beat - a) / (b - a)) / 20
                break
        else:
            now = 0.0
        return glow(RED, (0.95 - 0.17 * beat) * (0.6 - 0.4 * now * math.sin(math.tau * i / 32)))(beat, i)

    await Flow(
        body=[*body, (4.1, {})],  # still, facing the person
        light=[(0, shaking), (2.7, glow("warm", 0.8), 0.3), (3.4, glow("warm", 0.4), 0.7)],
        beat=1 / min(speed, 1.0),  # quicker than this the motor falls behind
        size=min(size, 1.05),
        follow=0.0,
    ).play(robot, "orange", face="open")
