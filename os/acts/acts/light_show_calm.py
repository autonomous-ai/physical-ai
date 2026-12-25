# Learned from: https://commons.wikimedia.org/wiki/File:Moon_jellyfish_at_National_Aquarium.webm
# Seconds 0–10, Sdkb, CC BY-SA 4.0. A bell rises, opens and rolls away as another comes up beneath it.
import asyncio
import math
import random

WATER = [
    ("blue", (3, 15, 80)),
    ("cyan", (0, 65, 87)),
    ("green", (6, 72, 44)),
    ("purple", (60, 19, 90)),
    ("warm", (95, 43, 9)),
]


def drift(t, way, width, pace):
    section = min(4, int(t / 10))
    here = WATER[section][1]
    there = WATER[min(4, section + 1)][1]
    fade = (1 - math.cos(math.pi * max(0, t - section * 10 - 6) / 4)) / 2
    tint = [a + (b - a) * fade for a, b in zip(here, there)]
    # Two soft bells drift across one another. Their rims expand as they rise.
    phase = math.tau * t / 10
    rise = (1 - math.cos(phase)) / 2
    centre = way * (phase / 2 + 0.21 * math.sin(phase * 2) * pace)
    breath = (1 - math.cos(phase - 0.6)) / 2
    pixels = []
    for i in range(32):
        angle = math.tau * i / 32 - centre
        first = (0.5 + 0.5 * math.cos(angle)) ** ((8 - 5 * rise) / width)
        next_one = (0.5 - 0.5 * math.cos(angle)) ** ((3 + 5 * rise) / width)
        rim = first * rise + next_one * (1 - rise)
        pixels.append(tuple(round(c * (0.26 + 0.34 * breath) + (0.31 * c + 20) * rim) for c in tint))
    return pixels


async def light_show_calm(robot, size=1.0, speed=1.0):
    """A quiet fifty-second light show. Two soft waves breathe past each other, from deep blue to dawn."""
    way = random.choice((-1, 1))
    width = max(0.5, min(1.5, size))
    pace = max(0.5, min(1.5, speed))
    for part, (name, _) in enumerate(WATER):
        frames = [drift(part * 10 + i / 10, way, width, pace) for i in range(101)]
        robot.light(name, frames=frames, step_ms=100)
        await asyncio.sleep(10)
