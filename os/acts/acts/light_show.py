# Learned from: https://mixkit.co/free-stock-video/woman-doing-a-dance-with-a-stick-in-fire-43684/
# Seconds 0–6, Mixkit, Mixkit Stock Video Free License. Down the left, under, overhead, lunge, flick back.
import asyncio
import math
import random

# The tip of the torch, in ring pixels from twelve o'clock. Keep counting through each turn.
PATH = ((0, -4), (1, -11), (1.5, -12), (2, -24), (2.6, -28), (3, -32),
        (3.7, -41), (4, -48), (4.5, -56), (5.2, -58), (5.5, -56), (6, -68))
COLOURS = [
    ("purple", (73, 5, 120)), ("pink", (120, 4, 49)),
    ("blue", (3, 24, 120)), ("cyan", (0, 104, 120)),
    ("green", (0, 111, 46)), ("yellow", (120, 86, 0)),
    ("orange", (120, 34, 0)), ("red", (120, 0, 9)),
    ("pink", (120, 6, 58)), ("purple", (73, 5, 120)),
]


def tip(seconds):
    for (a, start), (b, end) in zip(PATH, PATH[1:]):
        if seconds <= b:
            t = (seconds - a) / (b - a)
            return start + (end - start) * t * t * (3 - 2 * t)
    return PATH[-1][1]


def torch(way, width, pace, part, frame):
    t = frame / 20
    at = (part % 2) * 3 + t
    # Change the timing inside a phrase, keeping both ends fixed.
    head = way * tip(at + pace * math.sin(math.pi * at / 3))
    tint = COLOURS[part][1]
    following = COLOURS[min(part + 1, len(COLOURS) - 1)][1]
    mix = max(0, t - 2) ** 2
    colour = [a + (b - a) * mix for a, b in zip(tint, following)]
    # A second fire comes out opposite the first, then the two throw sparks together.
    phase = (part * 3 + t) / 30
    pair = math.sin(math.pi * phase) ** 2
    flare = pair * math.exp(-((at - 4.5) / 0.48) ** 2)
    pixels = []
    for i in range(32):
        angle = (i - head) * math.pi / 16
        flame = (0.5 + 0.5 * math.cos(angle)) ** width
        twin = (0.5 - 0.5 * math.cos(angle)) ** width * pair
        trail = (0.5 + 0.5 * math.cos(angle - way * 0.85)) ** 3
        spark = flare * (0.5 + 0.5 * math.sin(7 * angle)) ** 4
        hot = min(1, flame + twin + spark)
        pixels.append(tuple(round(c * (0.27 + 0.65 * trail) * (1 - hot) + crest * hot)
                            for c, crest in zip(colour, (120, 100, 62))))
    return pixels


async def light_show(robot, size=1.0, speed=1.0):
    """A thirty-second party light show: a spinning torch splits in two and scatters sparks around the ring."""
    way = random.choice((-1, 1))
    width = 16 / max(0.5, min(1.5, size))
    pace = max(-0.45, min(0.45, speed - 1))
    for part, (name, _) in enumerate(COLOURS):
        frames = [torch(way, width, pace, part, i) for i in range(61)]
        robot.light(name, frames=frames, step_ms=50)
        await asyncio.sleep(3)
