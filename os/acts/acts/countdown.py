import math
import random


async def countdown(robot, size=1.0, speed=1.0):
    """Nods away three arcs of light, one by one, then springs up on green."""
    depth = size * random.uniform(0.9, 1.05)
    # The body rounds each half-beat up to the next tenth of a second.
    half_beat = math.ceil(6 / speed)
    poses = []
    lights = []
    for left, colour in ((3, (240, 44, 0)), (2, (250, 104, 0)), (1, (255, 175, 0))):
        poses.extend([
            {"nod": -9 * depth, "elbow": -5 * depth, "seconds": 0.6},
            {"nod": 2 * depth, "elbow": 2 * depth, "seconds": 0.6},
        ])
        # A dark gap separates the three arcs so each beat visibly takes one away.
        dial = [colour if i // 11 < left and i % 11 < 8 else (0, 0, 0) for i in range(32)]
        lights.extend([dial] * 6)
    poses.append({"nod": 8 * depth, "elbow": 19 * depth, "shoulder": 9 * depth, "hold": 0.75})
    go = robot.move(*poses, hold=0, pace=speed)
    robot.light("green", frames=lights + [[(0, 220, 44)]], step_ms=round(100 * half_beat / 3), beside=go)
    await go
