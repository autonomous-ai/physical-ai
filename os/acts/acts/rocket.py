import asyncio
import math
import random


async def rocket(robot, size=1.0, speed=1.0):
    """Crouches with a rumble, blasts up in a white flare and banks away with a blue trail."""
    side = random.choice((-1, 1))
    height = min(1, size * random.uniform(0.94, 1.04))
    step = max(round(random.uniform(89, 96) / speed), math.ceil(81 * height), 40)
    poses, lights = [], []
    for i in range(73):
        # Compress on the pad, launch straight up, then bank at the top of the climb.
        load = rise(i, 0, 14)
        fire = rise(i, 20, 44)
        coast = 1 - rise(i, 51, 70)
        bank = rise(i, 38, 54) - rise(i, 54, 70)
        rumble = (rise(i, 4, 12) - rise(i, 14, 18)) * math.sin(i * math.pi / 4)
        poses.append({
            "shoulder": height * (-24 * load + 42 * rise(i, 18, 38)) * coast,
            "elbow": height * (-28 * load + 59 * fire) * coast,
            "nod": height * (17 * rise(i, 10, 20) - 17 * rise(i, 45, 66)),
            "turn": side * height * (2 * rumble + 19 * bank),
            "tilt": -side * height * (3 * rumble + 21 * (rise(i, 41, 56) - rise(i, 56, 72))),
        })
        # A fuse runs round the rim. A single white flare cools to blue and trails away.
        heat = rise(i, 0, 19) - rise(i, 30, 44)
        white = rise(i, 18, 25) - rise(i, 26, 43)
        blue = rise(i, 27, 43) - rise(i, 51, 72)
        ring = []
        for pixel in range(32):
            spark = ((1 + math.cos(math.tau * (pixel / 32 - side * i / 16))) / 2) ** 6
            ring.append((round(98 + heat * (95 + 58 * spark) - 72 * blue),
                         round(52 - 29 * heat + 49 * spark * heat + 174 * white + 72 * blue),
                         round(235 * white + (185 + 64 * spark) * blue)))
        lights.append(ring)

    flight = robot.draw(poses, step)
    robot.light("orange", frames=lights, step_ms=step, beside=flight)
    robot.say("[low, rumbling] Brrrrr...", beside=flight)
    await asyncio.wait({flight}, timeout=19 * step / 1000)
    if not flight.done():
        if random.choice((True, False)):
            robot.say("[excited, rising pitch] Fwoooosh!")
        else:
            robot.say("[excited] Vroooom!")
    await flight


def rise(i, start, end):
    t = max(0, min(1, (i - start) / (end - start)))
    return t * t * (3 - 2 * t)
