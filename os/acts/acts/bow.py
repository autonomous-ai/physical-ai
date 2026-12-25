import math
import random


async def bow(robot, size=1.0, speed=1.0):
    """Draws up tall, bows low over a pool of golden light, then rises with a little flourish."""
    side = random.choice((-1, 1))
    depth = min(1, size * random.uniform(0.91, 1.04))
    step = max(round(random.uniform(96, 107) / speed), math.ceil(82 * depth), 40)
    poses, lights = [], []
    for i in range(64):
        # Draw up first. The arm leads on the way down and the head is last to rise.
        tall = arch(i, 0, 10, 13, 30) + arch(i, 36, 53, 54, 63)
        bend = arch(i, 13, 30, 36, 53)
        chin = arch(i, 16, 32, 39, 57)
        flourish = arch(i, 0, 10, 11, 27) - arch(i, 40, 52, 53, 63)
        poses.append({
            "shoulder": depth * (6 * tall + 22 * arch(i, 11, 29, 35, 51)),
            "elbow": depth * (14 * tall - 25 * bend),
            "nod": -depth * (6 * tall * (1 - chin) + 17 * chin),
            "turn": side * depth * 11 * flourish,
            "tilt": -side * depth * 14 * (arch(i, 3, 12, 13, 29) - arch(i, 42, 54, 55, 63)),
        })
        # Two gold arcs meet as the shade bows, lighting the table under it.
        ring = []
        for pixel in range(32):
            glint = ((1 + math.cos(math.pi * (abs(pixel - 16) / 16 - bend))) / 2) ** 5
            gold = bend * (0.55 + 0.45 * glint) + 0.35 * tall * glint
            ring.append((round(98 + 154 * gold), round(52 + 143 * gold), round(101 * gold)))
        lights.append(ring)

    sweeping = robot.draw(poses, step)
    robot.light("warm", frames=lights, step_ms=step, beside=sweeping)
    if random.choice((True, False)):
        robot.say("[soft, gracious] Ta-daa.", beside=sweeping)
    else:
        robot.say("[warm, softly humming] Hmm-mm.", beside=sweeping)
    await sweeping


def arch(i, begin, top, leave, end):
    t = max(0, min(1, (i - begin) / (top - begin), (end - i) / (end - leave)))
    return t * t * (3 - 2 * t)
