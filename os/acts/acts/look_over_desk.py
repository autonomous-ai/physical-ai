# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp;
# they found it bowed too low, so it goes a third less far now.
import random

from pai_act.flow import Flow, weave


async def look_over_desk(robot, size=1.0, speed=1.0):
    """Leans down to the desk, tips its head one way and the other over it, and sits back: a small interest of its own."""
    side = random.choice((-1, 1))
    end = 17
    size *= random.uniform(0.92, 1.05)
    roll = 1.25 * side / size  # Flow stretches every joint by the size; the tilt keeps its own
    await Flow(
        body=weave(
            end,
            # The tilt goes 30 counts at most at a time, and never first: a roll stiff from rest reads as a hand (#13131).
            # Drawn so on 1 Jan 2027, after those films; not filmed since.
            turn=[(0.3, 3.4, 15 * side), (5.4, 9.3, -7 * side), (11.4, 14.8, 0)],
            nod=[(1, 3.8, -11), (5, 7, -4), (7.4, 9.6, -12), (10.6, 14.4, 0)],
            elbow=[(1.8, 5.2, -8), (9.2, 13, 0)],
            shoulder=[(3.6, 7.2, 6), (8.6, 12.4, -5), (13.8, 17, 0)],
            tilt=[(1.6, 4.2, roll), (6, 9, -roll), (12, 14.4, 0)],
        ),
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size,
        follow=0,
    ).play(robot)
