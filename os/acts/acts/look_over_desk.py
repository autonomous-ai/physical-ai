# Drawn by eye. Three viewers who weren't told what it is chose it from films of a real lamp;
# they found it bowed too low, so it goes a third less far now.
import random

from pai_act.flow import Flow, glow, weave


async def look_over_desk(robot, size=1.0, speed=1.0):
    """Leans down to the desk, tips its head one way and the other over it, and sits back: a small interest of its own."""
    side = random.choice((-1, 1))
    end = 17
    await Flow(
        body=weave(
            end,
            turn=[(0.3, 3.2, 13 * side), (10.4, 13.6, 0)],
            nod=[(1, 3.8, -6), (9.8, 13, 6), (14.2, 16.8, 0)],
            elbow=[(1.8, 5.2, -8), (9.2, 13, 0)],
            shoulder=[(3.6, 7.2, 6), (8.6, 12.4, -5), (13.8, 17, 0)],
            tilt=[(3.3, 5.8, 12 * side), (5.9, 9.3, -11 * side), (12.2, 15, 0)],
        ),
        light=[(0, glow("warm", 0.27)), (1.2, glow("warm", 0.47), 3), (9.4, glow("warm", 0.27), 4)],
        beat=min(1 / speed, 19.7 / end),  # one move is 20 s at most, however slow it's asked
        size=size * random.uniform(0.92, 1.05),
        follow=0,
    ).play(robot, "warm")
