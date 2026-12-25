# Learned from: https://mixkit.co/free-stock-video/silhouette-of-a-man-dancing-intensely-with-red-background-51756/
# Seconds 0–6, Mixkit, Mixkit Stock Video Free License. Hips cross and return in 1.95 s.
# The hand answers on the other side at 2.6 s, then a held pose on the last two beats.
import asyncio
import math
import random

COLOURS = [
    ("purple", (70, 3, 117)), ("blue", (4, 29, 120)),
    ("pink", (111, 2, 55)), ("orange", (118, 35, 0)),
    ("cyan", (0, 97, 111)), ("purple", (80, 6, 115)),
    ("red", (120, 7, 13)), ("warm", (104, 51, 4)),
]


def groove(part, beat, way, reach, pace):
    tint = COLOURS[part][1]
    reply = COLOURS[min(part + 1, len(COLOURS) - 1)][1]
    # Let the last two beats stand still and give their colour to the next phrase.
    change = (1 - math.cos(math.pi * max(0, beat - 10) / 2)) / 2
    base = [a + (b - a) * change for a, b in zip(tint, reply)]
    swing = min(beat, 10)
    accent = math.exp(-((beat - 5.2) / 0.52) ** 2)
    step = math.sin(math.pi * swing / 2)
    hips = way * reach * (step + pace * math.sin(math.pi * swing))
    hands = -hips * 1.2 + way * accent
    bounce = (0.5 + 0.5 * math.cos(math.tau * beat)) ** 2
    pixels = []
    for i in range(32):
        angle = i * math.tau / 32
        low = (0.5 - 0.5 * math.cos(angle - hips)) ** 5
        high = (0.5 + 0.5 * math.cos(angle - hands)) ** 10
        pulse = 0.23 + 0.21 * bounce + low * 0.53
        glint = min(1, high * (0.33 + 0.45 * bounce + accent))
        pixels.append(tuple(round(c * pulse * (1 - glint) + light * glint)
                            for c, light in zip(base, (120, 104, 74))))
    return pixels


async def light_show_music(robot, size=1.0, speed=1.0):
    """A forty-eight-second light show beside music. A low sway and a bright answering step on a steady beat."""
    way = random.choice((-1, 1))
    reach = max(0.4, min(1.15, size))
    pace = max(-0.25, min(0.25, speed - 1))
    for part, (name, _) in enumerate(COLOURS):
        frames = [groove(part, 12 * i / 75, way, reach, pace) for i in range(76)]
        # Twelve beats a phrase. The last frame lands exactly on the next first beat.
        robot.light(name, frames=frames, step_ms=80)
        await asyncio.sleep(6)
