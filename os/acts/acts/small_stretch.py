# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp.
import random

from pai_act.flow import Flow, glow, weave


async def small_stretch(robot, size=1.0, speed=1.0):
    """Rises slowly, rolls its head round and lets itself down again: a small stretch, at ease with nothing to do."""
    side = random.choice((-1, 1))
    end = 16.2
    await Flow(
        body=weave(
            end,
            elbow=[(0.3, 3.8, 16), (9, 12.8, -9), (13.4, 16.2, 0)],
            shoulder=[(1, 4.4, 10), (10.2, 13.4, 0)],
            nod=[(2, 4.8, 10), (5.8, 8.6, -9), (9.4, 12, 0)],
            tilt=[(4, 6.6, 13 * side), (7.2, 10.6, -13 * side), (12, 14.8, 0)],
            turn=[(7.8, 11, -10 * side), (12.8, 15.8, 0)],
        ),
        light=[
            (0, glow("warm", 0.27)),
            (0.6, glow("warm", 0.46), 3.6),
            (5.8, glow("warm", 0.36), 3),
            (10, glow("warm", 0.27), 4),
        ],
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size * random.uniform(0.92, 1.05),
        follow=0,
    ).play(robot, "warm")
