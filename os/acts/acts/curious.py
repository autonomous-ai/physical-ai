# Drawn by eye: it looks for something about the table. Down on one side, its light a sliver at the edge away from where it
# looks; up for a moment; down on the other side; up tall to see over it; and low once more, its head cocked: where is it?
# Ten of ten strangers saw it search curiously on a real lamp (30 Dec 2026). It was drawn as a game of hide and seek.
# The ring's unlit part is off, never dim: a tenth of the light looks lit on the real ring.
# The face stays level as it goes down, or it bows. The shoulder never moves; the arm rises twice, never fast.
import random

from pai_act.flow import PIXELS, Flow, glow

SUN = (1.0, 0.7, 0.05)


def arc(middle, wide):
    """A piece of the ring, ``wide`` pixels to either side of ``middle``, still; the rest is off."""

    def paint(beat, i):
        away = abs((i - middle + PIXELS / 2) % PIXELS - PIXELS / 2)
        return tuple(c * min(1.0, max(0.0, wide + 0.5 - away)) for c in SUN)

    return paint


async def curious(robot, size=1.0, speed=1.0):
    """Looks about for something: low on one side, up, low on the other, up tall, and down once more: where is it?"""
    side = random.choice((-1, 1))
    w = random.uniform(-0.05, 0.08)  # how long it looks down there

    def at(elbow, nod, turn=0.0, tilt=0.0):
        return {"elbow": elbow, "nod": nod, "turn": turn * side, "tilt": tilt * side}

    def edge(to, wide):  # the edge of the ring away from where it looks, when it looks to the side ``to``
        return arc(PIXELS / 2 - 7 * to * side, wide)

    a = 1.1  # down on one side
    b = a + 0.45 + w  # half its light
    c = b + 0.8  # up
    d = c + 1.35  # down, the other side
    e = d + 0.2 + w  # up again at once
    f = e + 1.45  # low once more
    g = f + 0.95 - w  # a quick look down
    await Flow(
        body=[
            (0.45, at(0, 6)),
            (0.6, at(0, 6)),
            (a, at(-13, -5, 8, 14)),
            (b, at(-14, -5, 8, 15)),
            (b + 0.3, at(-14, 3, 4, 10)),
            (c, at(-14, 4, 4, 9)),
            # Up from there with the head alone.
            (c + 0.4, at(-13, 16, -3, -12)),
            (d - 0.5, at(-12, 15, -3, -13)),
            (d, at(-14, -4, -8, -15)),
            (e, at(-14, -4, -8, -15)),
            # Up tall, the arm with it, and it doesn't stay.
            (e + 0.42, at(-6, 12, 2, 8)),
            (e + 0.85, at(3, 15, 3, 13)),
            # Low in front, its face up.
            (f, at(-19, 17, 3, 15)),
            (g, at(-20, 17, 3, 16)),
            # A quick look down: there? No.
            (g + 0.3, at(-21, 5, -3, 2)),
            (g + 0.65, at(-20, 17, -3, -14)),
            (g + 1.5, at(-20, 17, -3, -16)),
            (g + 2.5, {}),
        ],
        light=[
            (0, glow(SUN, 0.6)),
            (0.1, arc(16, 7), 0.2),
            (a - 0.35, edge(1, 1.5), 0.2),
            (b, edge(1, 7), 0.15),
            (c + 0.05, glow(SUN, 1.0), 0.12),
            (c + 0.45, arc(16, 7), 0.2),
            (d - 0.35, edge(-1, 1.5), 0.2),
            (e + 0.05, glow(SUN, 1.0), 0.12),
            (f - 0.35, arc(16 - 2 * side, 7), 0.2),
            (g + 0.02, glow(SUN, 1.0), 0.12),
            (g + 0.4, arc(16 + 2 * side, 7), 0.2),
            (g + 2.2, glow(SUN, 0.6), 0.3),
        ],
        beat=random.uniform(0.98, 1.03) / min(max(speed, 0.9), 1.1),
        size=min(size, 1.0),
        follow=0.0,
    ).play(robot, "yellow")
