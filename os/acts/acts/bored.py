import math
import random


async def bored(robot, size=1.0, speed=1.0):
    """Slumps to one side with a sigh, glances away and taps three times, each tap fainter."""
    side = random.choice((-1, 1))
    lean = min(1, size * random.uniform(0.9, 1.05))
    step = max(round(random.uniform(94, 103) / speed), math.ceil(78 * lean), 40)
    poses, lights = [], []
    for i in range(77):
        # Prop the head to one side, look away, then idly tap three times.
        slump = drift(i, 0, 19) - drift(i, 57, 73)
        head = drift(i, 3, 23) - drift(i, 60, 76)
        glance = drift(i, 22, 34) - drift(i, 50, 73)
        tap = sum(weight * bump(i - start) for start, weight in [(34, 1), (41, 0.72), (49, 0.4)])
        poses.append({
            "shoulder": lean * (6 * slump - 5 * glance + 4 * tap),
            "elbow": lean * (-10 * slump + 5 * glance - 8 * tap),
            "nod": lean * (-5 * head + 8 * glance - 6 * tap),
            "turn": side * lean * (9 * slump - 29 * glance),
            "tilt": side * lean * (30 * head - 12 * glance - 5 * tap),
        })
        # A lilac pool slips down one edge. A little ripple answers each tap.
        ring = []
        for pixel in range(32):
            angle = math.tau * pixel / 32 - side * (2.4 * slump - 1.2 * glance)
            pool = head * ((1 + math.cos(angle)) / 2) ** 3
            ring.append((round(98 - 75 * head + 47 * pool + 68 * tap),
                         round(52 - 40 * head + 28 * pool + 44 * tap),
                         round(34 * head + 105 * pool + 76 * tap)))
        lights.append(ring)

    slouch = robot.draw(poses, step)
    robot.light("purple", frames=lights, step_ms=step, beside=slouch)
    if random.choice((True, False)):
        robot.say("[bored, sighs] Haaaaah.", beside=slouch)
    else:
        robot.say("[flat, drawn out] Mmmph.", beside=slouch)
    await slouch


def drift(i, start, end):
    t = max(0, min(1, (i - start) / (end - start)))
    return t * t * (3 - 2 * t)


def bump(i):
    return math.sin(math.pi * i / 7) ** 2 if 0 <= i <= 7 else 0
