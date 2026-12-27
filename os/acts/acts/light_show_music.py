# Learned from: https://mixkit.co/free-stock-video/silhouette-of-a-man-dancing-intensely-with-red-background-51756/
# Seconds 0–6, Mixkit, Mixkit Stock Video Free License. Hips cross and return in 1.95 s.
# The hand answers on the other side at 2.6 s, then a held pose on the last two beats.
import math
import random

from pai_act.flow import Flow

NEEDS = ("body", "light")
COLOURS = [
    ("purple", (70, 3, 117)), ("blue", (4, 29, 120)),
    ("pink", (111, 2, 55)), ("orange", (118, 35, 0)),
    ("cyan", (0, 97, 111)), ("purple", (80, 6, 115)),
    ("red", (120, 7, 13)), ("warm", (104, 51, 4)),
]


def groove(part, beat, way, reach, pace, chorus):
    tint = COLOURS[part][1]
    reply = COLOURS[min(part + 1, len(COLOURS) - 1)][1]
    # Let the last two beats pass their colour to the next phrase.
    change = (1 - math.cos(math.pi * max(0, beat - 10) / 2)) / 2
    base = [a + (b - a) * change for a, b in zip(tint, reply)]
    swing = min(beat, 10)
    accent = math.exp(-((beat - 5.2) / 0.52) ** 2)
    step = math.sin(math.pi * swing / 2)
    hips = way * reach * (step + pace * math.sin(math.pi * swing))
    hands = -hips * 1.2 + way * accent
    bounce = (0.5 + 0.5 * math.cos(math.tau * beat)) ** 2
    # At the top of the lift the two dancers fill the ring together.
    lift = math.sin(math.pi * beat / 12) ** 4 if chorus else 0
    pixels = []
    for i in range(32):
        angle = i * math.tau / 32
        low = (0.5 - 0.5 * math.cos(angle - hips)) ** (5 - 3 * lift)
        high = (0.5 + 0.5 * math.cos(angle - hands)) ** (10 - 8 * lift)
        pulse = 0.19 + 0.25 * bounce + low * 0.53
        glint = min(1, high * (0.33 + 0.45 * bounce + accent) + lift * (0.25 + 0.42 * bounce))
        pixels.append(tuple(round(c * pulse * (1 - glint) + light * glint)
                            for c, light in zip(base, (120, 104, 74))))
    return pixels


async def light_show_music(robot, size=1.0, speed=1.0):
    """Rocks on the beat for forty-eight seconds, opening wide with a bright chorus and easing back to warm."""
    way = random.choice((-1, 1))
    reach = max(0.4, min(1.15, size))
    pace = max(-0.25, min(0.25, speed - 1))
    for part, (name, _) in enumerate(COLOURS):
        # A slow rock over twelve beats, a little dip on each. One chorus from 24 to 36 seconds.
        chorus = part in (4, 5)
        turn = way * (19 if chorus else 9)
        lift = 23 if chorus else 9
        low = {"turn": turn, "shoulder": -6, "elbow": -9, "nod": -5, "dip": 4 if chorus else 2.5}
        high = {"turn": 0, "shoulder": lift * 0.6, "elbow": lift, "nod": lift * 0.6}
        move = Flow([(2.8, low), (5.8, high), (8.8, low | {"turn": -turn}), (11.7, {})],
                    beat=0.5, size=min(size, 1.1))
        frames = [groove(part, 12 * i / 100, way, reach, pace, chorus) for i in range(101)]
        going = move.play(robot)
        robot.light(name, frames=frames, step_ms=60, beside=going)
        await going
