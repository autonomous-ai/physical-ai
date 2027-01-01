# Drawn by eye: a dog that hears a word it doesn't know. Worked out on the model at the real rest: tilt - with turn + and the face a little
# down rolls the head 15 to 22 degrees and leaves it on the viewer; the other side rolls it half as much. So always this side, and never
# the other: two sides are looking around. The ring's lit part tips with the head, and somewhat farther.
import random

from pai_act.flow import COLOURS, Flow


def face(keys, blinks):
    """The ring's lit part. ``keys``: (beat, degrees tipped clockwise, each half's way from the middle, its half length, level)."""

    def paint(beat, i):
        before = after = keys[0]
        for one, two in zip(keys, keys[1:]):
            if beat >= one[0]:
                before, after = one, two
        k = min(1.0, max(0.0, (beat - before[0]) / (after[0] - before[0]))) if after[0] > before[0] else 0.0
        k = k * k * (3 - 2 * k)
        _, tip, apart, half, level = (x + (y - x) * k for x, y in zip(before, after))
        far = abs((i * 11.25 - tip + 180) % 360 - 180)
        lit = min(1.0, max(0.0, (half - abs(far - apart)) / 11.25 + 0.5))
        for at in blinks:
            lit *= 1 - 0.92 * max(0.0, 1 - abs(beat - at) / 0.2) ** 0.6
        return tuple(level * max(0.02, lit) * c for c in COLOURS["warm"])

    return paint


def cocked(tilt, elbow, nod):
    return {"elbow": elbow, "nod": nod, "tilt": -tilt, "turn": 1.1 * tilt}


async def tilt(robot, size=1.0, speed=1.0):
    """Tips its head to one side, coming down a little, and holds it: listening, or not quite sure."""
    # Pricks up at you, cocks its head, blinks; half straightens, and cocks it further the same way: huh? what's that?
    a = 0.75  # pricked up
    b = a + 0.3
    c = b + 1.0  # cocked
    d = c + 2.0 + random.uniform(-0.1, 0.15)
    e = d + 0.95  # upright again: once more, please?
    f = e + 0.35
    g = f + 1.0  # and cocked further
    h = g + 2.2
    await Flow(
        body=[
            (a, {"elbow": 6, "nod": 11}),
            (b, {"elbow": 6, "nod": 11}),
            (c, cocked(15, 4, -9)),
            (d, cocked(17, 3, -11)),
            (e, cocked(5, 6, 9)),
            (f, cocked(5, 6, 9)),
            (g, cocked(18, 0, -16)),
            (h, cocked(18, 1, -14)),
            (h + 1.6, {}),
        ],
        light=[(0, face([(0, 0, 90, 100, 0.5), (0.5, 0, 47, 20, 0.9), (b, 0, 47, 20, 0.9), (c, -20, 47, 20, 0.9), (d, -26, 47, 20, 0.9),
                         (e, 0, 47, 20, 0.9), (f, 0, 47, 20, 0.9), (g, -32, 47, 20, 0.9), (h, -32, 47, 20, 0.9), (h + 1.1, 0, 47, 20, 0.7),
                         (h + 1.6, 0, 90, 100, 0.5)], (c + 1.0, g + 1.1)))],
        beat=1 / min(max(speed, 0.8), 1.2),  # slower, and it would last over 13 s
        size=min(size, 1.0),  # the head rolls 18 degrees as drawn, and goes no further
        follow=0.0,
    ).play(robot, "warm")
