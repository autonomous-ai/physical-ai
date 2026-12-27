# Learned from: https://commons.wikimedia.org/wiki/File:Moon_jellyfish_at_National_Aquarium.webm
# Seconds 0–10, Sdkb, CC BY-SA 4.0. A bell rises, opens and rolls away as another comes up beneath it.
import math
import random


NEEDS = ("body", "light")


def drift(t, way, width, pace):
    # Stay in deep indigo. The bell fills the ring once, then all that is left is the ember.
    phase = math.tau * t / 10
    centre = way * (phase / 2 + 0.21 * math.sin(phase * 2) * pace)
    rise = (1 - math.cos(phase)) / 2
    dawn = (1 - math.cos(math.pi * min(1, t / 16))) / 2
    swell = math.exp(-((t - 35) / 5.2) ** 2)
    dusk = (1 - math.cos(math.pi * max(0, t - 38) / 12)) / 2
    pixels = []
    for i in range(32):
        angle = math.tau * i / 32 - centre
        first = (0.5 + 0.5 * math.cos(angle)) ** ((8 - 5 * rise) / width)
        next_one = (0.5 - 0.5 * math.cos(angle)) ** ((3 + 5 * rise) / width)
        rim = first * rise + next_one * (1 - rise)
        level = (0.03 + 0.19 * dawn + 0.53 * swell) * (0.55 + 0.45 * rim + 0.25 * swell)
        pixels.append(tuple(round(c * level * (1 - dusk) + ember * dusk)
                            for c, ember in zip((26, 37, 120), (12, 3, 0))))
    return pixels


def float_up(t, way, height):
    # Half a turn of the bell per breath. The base leads, the chin trails the arm.
    phase = math.pi * t / 10

    def rise(delay):
        return math.sin(phase - delay * math.sin(phase)) ** 2

    return {
        "turn": way * math.sin(phase),
        "shoulder": height * 0.62 * rise(0.04),
        "elbow": height * rise(0.09),
        "nod": height * 0.58 * rise(0.16),
    }


async def light_show_calm(robot, size=1.0, speed=1.0):
    """Drifts through fifty seconds of deep indigo, rising once in a long swell and sinking to a dim ember."""
    way = random.choice((-1, 1))
    width = max(0.5, min(1.5, size))
    pace = max(0.5, min(1.5, speed))
    scale = min(1.15, size)
    # The fourth breath crests at 35 seconds. Let the last one sink below standing.
    for part, (turn, height) in enumerate([(7, -7), (-10, 9), (12, -9), (-15, 23), (8, -8)]):
        poses = [float_up(i / 10, way * turn * scale, height * scale) for i in range(101)]
        frames = [drift(part * 10 + i / 10, way, width, pace) for i in range(101)]
        going = robot.draw(poses, step_ms=100)
        robot.light("blue" if part < 4 else "warm", frames=frames, step_ms=100, beside=going)
        await going
