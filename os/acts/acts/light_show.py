# Learned from: https://mixkit.co/free-stock-video/woman-doing-a-dance-with-a-stick-in-fire-43684/
# Seconds 0–6, Mixkit, Mixkit Stock Video Free License. Down the left, under, overhead, lunge, flick back.
import math
import random

from pai_act.flow import COLOURS, Flow

# Fireworks: when each opens, its colour, and where on the ring it opens, in pixels from twelve o'clock.
# They come alone at first, then two together; and after a held breath six at the last lift.
ROCKETS = (
    (2.2, "yellow", 0), (6.0, "blue", -3), (9.8, "pink", 3), (13.0, "green", 0),
    (15.6, "purple", 4), (16.3, "orange", -4),
    # Nothing for a moment, as everybody waits.
    (21.4, "yellow", 0), (22.1, "pink", -6), (22.6, "cyan", 6), (23.2, "red", -3), (23.7, "green", 4), (24.3, "white", 0),
)
UP = 1.5  # seconds a spark climbs before it opens


def fireworks(way, width, pace, seconds):
    pixels = [[1.5, 0.6, 0.3] for _ in range(32)]
    for opens, name, where in ROCKETS:
        since = seconds - opens
        if not -UP < since < 3.2:
            continue
        tint = COLOURS[name]
        for i in range(32):
            if since < 0:
                # Two sparks climb from the foot of the ring, slower and slower, and meet where it opens.
                climbed = 1 - (since / UP) ** 2
                away = abs(abs((i - where * way + 16) % 32 - 16) - 16 * (1 - climbed))
                lit = 0.55 * math.exp(-((away / 1.1) ** 2))
                add = (120 * lit, 74 * lit, 22 * lit)
            else:
                # It opens at once, white in its middle, runs down both sides and goes out in glints.
                away = abs((i - where * way + 16) % 32 - 16)
                front = 13 * width * (1 - math.exp(-since * 2.6))
                inside = 1 / (1 + math.exp((away - front) * 1.4))
                fades = math.exp(-since * (1.45 + 0.3 * pace))
                glint = 0.62 + 0.38 * math.sin(i * 2.4 + since * (7 + i % 5)) if since > 0.5 else 1
                hot = math.exp(-since * 7) * math.exp(-((away / 5) ** 2))
                add = [120 * (c * inside * fades * glint + hot) for c in tint]
            pixels[i] = [a + b for a, b in zip(pixels[i], add)]
    # While it waits for the last ones it glows, a little more with each breath.
    waits = max(0, min(1, (seconds - 18.6) / 1.2)) * max(0, min(1, (21.4 - seconds) / 0.8))
    pixels = [[a + b * waits * (0.10 + 0.05 * math.sin(seconds * 4)) for a, b in zip(pixel, (120, 58, 8))] for pixel in pixels]
    # What is left is the warm light they had.
    home = (1 - math.cos(math.pi * max(0, min(1, (seconds - 27) / 2.6)))) / 2
    return [tuple(round(min(120, c) * (1 - home) + warm * home) for c, warm in zip(pixel, (68, 33, 6))) for pixel in pixels]


async def light_show(robot, size=1.0, speed=1.0):
    """Sends up fireworks for thirty seconds: sparks climb and open in colour, then a held breath, six at once, and a warm glow."""
    way = random.choice((-1, 1))
    width = max(0.7, min(1.3, size))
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
        going = move.play(robot)
        # A spark that opens needs a picture every 60 ms, so a long move has two lights.
        parts = math.ceil(move.seconds / 6.1)
        each = move.seconds / parts
        for part in range(parts):
            if part:
                await move.at(move.beats * part / parts)
            frames = [fireworks(way, width, pace, start + part * each + i * each / 100) for i in range(101)]
            robot.light(colour, frames=frames, step_ms=round(each * 10), beside=None if part else going)
        await going
