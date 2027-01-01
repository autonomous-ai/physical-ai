# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp.
import random

from pai_act.flow import Flow, weave


async def follow_something(robot, size=1.0, speed=1.0):
    """Dips its head and slowly follows something small across the desk, then loses interest: quietly busy by itself."""
    side = random.choice((-1, 1))  # where it comes from

    end = 17
    size *= random.uniform(0.95, 1.05)
    roll = 1.25 * side / size  # Flow stretches every joint by the size; the tilt keeps its own
    await Flow(
        body=weave(
            end,
            # The nod's motor sticks on a slow start.
            ramps={"nod": 0.2, "tilt": 0.45, "turn": 0.45, "elbow": 0.45},
            # The tilt goes 30 counts at most at a time, and never first: a roll stiff from rest reads as a hand (#13131).
            # Drawn so on 1 Jan 2027, after those films; not filmed since.
            nod=[(0.3, 1.7, -14), (10.3, 11.7, 0)],
            turn=[(1, 4, -16 * side), (4.8, 10.6, 17 * side), (12.8, 16.4, 0)],
            tilt=[(1.4, 3.8, -roll), (5.4, 9.4, roll), (13.2, 15.6, 0)],
            elbow=[(2.8, 5.6, -9), (9.9, 13.2, 8), (14, 16.9, 0)],
        ),
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size,
        follow=0,
    ).play(robot)
