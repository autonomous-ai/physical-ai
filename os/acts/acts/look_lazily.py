# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp.
import random

from pai_act.flow import Flow, weave


async def look_lazily(robot, size=1.0, speed=1.0):
    """Looks lazily to one side, sits back a while and comes home by the other: idle and content, in no hurry."""
    side = random.choice((-1, 1))

    end = 16.8
    size *= random.uniform(0.92, 1.05)
    roll = 1.25 * side / size  # Flow stretches every joint by the size; the tilt keeps its own
    await Flow(
        body=weave(
            end,
            # The tilt goes 30 counts at most at a time, and never first: a roll stiff from rest reads as a hand (#13131).
            # Drawn so on 1 Jan 2027, after those films; not filmed since.
            turn=[(0.5, 4.6, 18 * side), (8.2, 12.6, -14 * side), (13.6, 16.6, 0)],
            tilt=[(1.2, 4, roll), (9, 12, -roll), (14, 16.2, 0)],
            nod=[(1.6, 4, -6), (4.6, 7.4, 9), (10, 13, 0)],
            shoulder=[(3.6, 6.8, -6), (11.4, 14.6, 0)],
            elbow=[(5.4, 9, -12), (12.6, 16.4, 0)],
        ),
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size,
        follow=0,
    ).play(robot)
