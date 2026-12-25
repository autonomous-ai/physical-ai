import math
import random


async def dog_waits(robot, size=1.0, speed=1.0):
    """Sits back like a dog waiting for a treat, cocks its head and wags its whole body with a little bark."""
    side = random.choice((-1, 1))
    stretch = min(1, size * random.uniform(0.92, 1.04))
    step = max(round(random.uniform(94, 103) / speed), math.ceil(80 * stretch), 40)
    poses, lights = [], []
    for i in range(76):
        # Sit back, ears up. The wiggle starts at the base and catches the chin a beat later.
        sit = settle(i)
        cock = settle(i - 9, 11, 10, 22)
        wag = settle(i - 31, 7, 26, 34)
        beat = (i - 32) * math.tau / 18
        hips = wag * math.sin(beat)
        chin = wag * math.sin(beat - 0.8)
        perk = wag * (1 - math.cos(beat)) / 2
        poses.append({
            "shoulder": stretch * (-28 * sit + 7 * perk),
            "elbow": stretch * (-25 * settle(i - 2) + 15 * perk),
            "nod": stretch * (17 * settle(i - 3) - 6 * perk),
            "turn": side * stretch * (6 * cock + 15 * hips),
            "tilt": side * stretch * (32 * cock - 18 * chin),
        })
        # Two bright tips follow the head, then wag with it.
        glow = 0.45 * cock + 0.7 * wag + 0.28 * perk
        ring = []
        for pixel in range(32):
            angle = math.tau * pixel / 32 - side * (0.7 * cock + hips)
            tips = glow * math.cos(angle) ** 8
            ring.append((round(95 + 55 * sit + 100 * tips), round(51 + 26 * sit + 145 * tips), round(96 * tips)))
        lights.append(ring)

    waiting = robot.draw(poses, step)
    robot.light("warm", frames=lights, step_ms=step, beside=waiting)
    if random.choice((True, False)):
        robot.say("[curious, soft] Rrruff?", beside=waiting)
    else:
        robot.say("[playful] Arf? Arf?", beside=waiting)
    await waiting


def settle(i, rise=14, leave=57, end=72):
    t = max(0, min(1, i / rise, (end - i) / (end - leave)))
    return t * t * (3 - 2 * t)
