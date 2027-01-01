# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp.
import random

from pai_act.flow import Flow, weave


async def small_stretch(robot, size=1.0, speed=1.0):
    """Rises slowly, rolls its head round and lets itself down again: a small stretch, at ease with nothing to do."""
    side = random.choice((-1, 1))
    end = 16.2
    size *= random.uniform(0.92, 1.05)
    roll = 1.25 * side / size  # Flow stretches every joint by the size; the tilt keeps its own
    await Flow(
        body=weave(
            end,
            # The tilt goes 30 counts at most at a time, and never first: a roll stiff from rest reads as a hand (#13131).
            # Drawn so on 1 Jan 2027, after those films; not filmed since.
            elbow=[(0.3, 3.8, 16), (9, 12.8, -9), (13.4, 16.2, 0)],
            shoulder=[(1, 4.4, 10), (10.2, 13.4, 0)],
            nod=[(2, 4.8, 10), (5.6, 8.6, -12), (9.4, 12.4, 0)],
            turn=[(3.6, 6.8, 12 * side), (7.2, 11, -13 * side), (12.4, 15.8, 0)],
            tilt=[(4.4, 6.8, roll), (7.6, 10.6, -roll), (12.8, 15.2, 0)],
        ),
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size,
        follow=0,
    ).play(robot)
