# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp.
import random

from pai_act.flow import Flow, weave


async def look_lazily(robot, size=1.0, speed=1.0):
    """Looks lazily to one side, sits back a while and comes home by the other: idle and content, in no hurry."""
    side = random.choice((-1, 1))

    end = 16.8
    await Flow(
        body=weave(
            end,
            tilt=[(0.5, 3, 10 * side), (8, 11.2, -10 * side), (12.8, 15.6, 0)],
            turn=[(1.2, 4.8, 18 * side), (8.8, 12.8, -9 * side), (13.8, 16.6, 0)],
            nod=[(2.4, 5.2, 9), (10, 13, 0)],
            shoulder=[(3.6, 6.8, -6), (11.4, 14.6, 0)],
            elbow=[(5.4, 9, -12), (12.6, 16.4, 0)],
        ),
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size * random.uniform(0.92, 1.05),
        follow=0,
    ).play(robot)
