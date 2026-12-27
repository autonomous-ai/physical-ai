# Learned from: https://mixkit.co/free-stock-video/woman-doing-a-dance-with-a-stick-in-fire-43684/
# Seconds 0–6, Mixkit, Mixkit Stock Video Free License. Down the left, under, overhead, lunge, flick back.
import math
import random

from pai_act.flow import Flow

# Position in pixels from twelve o'clock. Keep counting through both turns.
NEEDS = ("body", "light")
PATH = ((0, -4), (1, -11), (1.5, -12), (2, -24), (2.6, -28), (3, -32),
        (3.7, -41), (4, -48), (4.5, -56), (5.2, -58), (5.5, -56), (6, -68))
COLOURS = [
    (73, 5, 120), (120, 4, 49), (3, 24, 120), (0, 104, 120), (0, 111, 46),
    (120, 86, 0), (120, 34, 0), (120, 0, 9), (120, 61, 8), (120, 63, 10),
]


def tip(seconds):
    for (a, start), (b, end) in zip(PATH, PATH[1:]):
        if seconds <= b:
            t = (seconds - a) / (b - a)
            return start + (end - start) * t * t * (3 - 2 * t)
    return PATH[-1][1]


def torch(way, width, pace, seconds):
    at = seconds % 6
    head = way * tip(at + pace * math.sin(math.pi * at / 3))
    part = min(9, int(seconds / 3))
    mix = max(0, seconds - 3 * part - 2) ** 2
    tint = COLOURS[part]
    following = COLOURS[min(part + 1, 9)]
    colour = [a + (b - a) * mix for a, b in zip(tint, following)]

    # A second flame gathers opposite the first. Both open into one full burst at the top of the lift.
    build = min(1, seconds / 24)
    burst = math.exp(-((seconds - 24) / (0.64 if seconds < 24 else 1.7)) ** 2)
    finish = (1 - math.cos(math.pi * max(0, seconds - 24) / 6)) / 2
    pixels = []
    for i in range(32):
        angle = (i - head) * math.pi / 16
        flame = (0.5 + 0.5 * math.cos(angle)) ** width
        twin = (0.5 - 0.5 * math.cos(angle)) ** width * build**2
        trail = (0.5 + 0.5 * math.cos(angle - way * 0.85)) ** 3
        hot = flame + twin
        pixel = []
        for c, crest, white, warm in zip(colour, (120, 100, 62), (120, 117, 98), (68, 33, 6)):
            fire = (c * (0.27 + 0.65 * trail) * (1 - hot) + crest * hot) * (0.48 + 0.52 * build)
            lit = fire * (1 - burst) + white * burst
            pixel.append(round(lit * (1 - finish) + warm * finish))
        pixels.append(tuple(pixel))
    return pixels


async def light_show(robot, size=1.0, speed=1.0):
    """Sways under spinning fire for thirty seconds, lifting into one bright burst and settling to a warm glow."""
    way = random.choice((-1, 1))
    width = 16 / max(0.5, min(1.5, size))
    pace = max(-0.45, min(0.45, speed - 1))

    def reach(turn, shoulder, elbow, nod):
        return {"turn": turn * way, "shoulder": shoulder, "elbow": elbow, "nod": nod}

    # Draw bigger arcs each pass. Keep the whole last lift and its descent in the same move.
    arcs = [
        (0, "purple", [(1.4, reach(-9, -5, -10, -5)), (3.4, reach(10, 7, 9, 6)), (5.7, {})]),
        (6, "blue", [(1.6, reach(-13, -8, -13, -6)), (4, reach(14, 8, 13, 8)), (5.7, {})]),
        (12, "green", [(1.8, reach(-16, -10, -15, -7)), (3.8, reach(16, 11, 16, 10)), (5.7, {})]),
        (18, "orange", [
            (1.7, reach(-18, -13, -17, -9)), (3.5, reach(19, -4, -9, -5)),
            (5.8, reach(0, 17, 28, 15)), (8.4, reach(-13, 5, 9, 4)),
            (10.2, reach(6, -4, -6, -4)), (11.7, {}),
        ]),
    ]
    for start, colour, body in arcs:
        move = Flow(body, beat=1, size=min(size, 1.1))
        frames = [torch(way, width, pace, start + i * move.seconds / 100) for i in range(101)]
        going = move.play(robot)
        robot.light(colour, frames=frames, step_ms=round(move.seconds * 10), beside=going)
        await going
