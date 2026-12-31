# Drawn by eye: a bang in front of it. Its head flies up and back, its light falls to a thin rim in one go, and it stares.
# It comes halfway, flinches once more, only with the head, and then sees that it's nothing. Never low: that reads as sad.
import math
import random

from pai_act.flow import Flow

ICE = (0.75, 0.9, 1)
WARM = (1.0, 0.55, 0.0)


def between(keys, beat):
    """The value at a beat, going softly from one (beat, value) to the next."""
    for (a, p), (b, q) in zip(keys, keys[1:]):
        if beat < b:
            k = max(0.0, (beat - a) / (b - a))
            return p + (q - p) * k * k * (3 - 2 * k)
    return keys[-1][1]


async def startle(robot, size=1.0, speed=1.0):
    """Jerks back from a bang, its light gone to a thin rim, stares, dares halfway, flinches, then breathes out: startled."""
    side = random.choice((-1, 1))
    w = random.uniform(-0.08, 0.12)
    jump = {"elbow": 8, "nod": 17, "turn": -15 * side, "tilt": 0}
    half = {"elbow": 1, "nod": 3, "turn": 3 * side}
    a = 0.5  # bang
    b = a + 1.95 + w  # it dares
    c = b + 1.3  # was that it again?
    d = c + 1.15 - w  # no, nothing

    # How much of the ring shows, from its top down; how bright; how warm.
    shows = [(0, 1), (a, 1), (a + 0.12, 0.16), (b, 0.16), (b + 0.8, 0.5), (c, 0.5), (c + 0.12, 0.2), (d, 0.2), (d + 1.1, 1)]
    level = [(0, 0.8), (a, 0.8), (a + 0.12, 0.7), (d, 0.7), (d + 1.1, 0.8), (d + 2.1, 0.3), (d + 3.1, 0.45)]
    warmth = [(0, 1), (a, 1), (a + 0.1, 0), (d + 0.2, 0), (d + 1.0, 1)]
    fright = [(0, 0), (a, 0), (a + 0.3, 0.15), (b, 0.15), (b + 0.6, 0.05), (c, 0.05), (c + 0.3, 0.1), (d + 0.4, 0)]

    def ring(beat, i):
        depth = (1 - math.cos(math.tau * i / 32)) / 2  # 0 at the top of the ring, 1 at its foot
        lit = between(level, beat) + between(fright, beat) * math.cos(math.tau * (beat - a) / 0.47)
        share = lit * (0.04 + 0.96 * min(1.0, max(0.0, (between(shows, beat) * 1.12 - depth) / 0.12)))
        k = between(warmth, beat)
        return tuple(share * (cold + (warm - cold) * k) for cold, warm in zip(ICE, WARM))

    await Flow(
        body=[
            # Busy with something, but not low, or it is a bow.
            (0.35, {"shoulder": 0, "elbow": -4, "nod": -3, "turn": 5 * side}),
            (a, {"elbow": -4, "nod": -3, "turn": 5 * side}),
            (a + 0.42, jump),
            (b - 0.4, jump), (b, jump | {"nod": 15}),
            (b + 0.8, half), (c, half | {"nod": 4}),
            (c + 0.32, {"elbow": 1, "nod": 14, "turn": -9 * side}),
            (d, {"elbow": 0, "nod": 13, "turn": -9 * side}),
            # It looks at you, and the breath goes out of it.
            (d + 0.8, {"elbow": -1, "nod": 9, "turn": 0}),
            (d + 1.2, {"elbow": -1, "nod": 10, "turn": 0}),
            (d + 2.1, {"elbow": -8, "nod": 0, "turn": 2 * side}),
            (d + 2.4, {"elbow": -8, "nod": 0, "turn": 2 * side}),
            (d + 3.3, {}),
        ],
        light=[(0, ring)],
        beat=random.uniform(0.98, 1.03) / min(speed, 1.15),
        size=min(size, 1.04),
        follow=0.0,
    ).play(robot, "white", face="open")
