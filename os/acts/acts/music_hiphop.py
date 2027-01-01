# Its face stays on you and is never held low, or it reads as shy. A small nod to one side, a small one to the other,
# then a big one straight at you that stops dead at the bottom. Three bars, the second begun on the other side, the last cut short.
import math
import random

from pai_act.flow import Flow

VIOLET, MAGENTA, ORANGE = (0.42, 0.0, 1.0), (1.0, 0.0, 0.5), (1.0, 0.24, 0.0)


def _hits(hits, end):
    """Each landing strikes the ring in its own colour, full at once, and sinks slowly to a glow: never out."""

    def paint(beat, i):
        foot = (1 - math.cos(2 * math.pi * i / 32)) / 2  # 0 at the top, 1 at the foot
        level, colour = 0.26, VIOLET
        for at, hard, its in hits:
            since = beat - at + 0.14
            if since <= 0:
                break
            up = min(1.0, since / 0.14)
            left = math.exp(-max(0.0, since - 0.14 - 0.4 * hard) / 0.3)  # a big one stands as long as the head does
            struck = 0.24 + 0.5 * left * (hard + (1 - hard) * foot)
            level += (struck - level) * up
            colour = tuple(a + (b - a) * up for a, b in zip(colour, its))
        level += (0.4 - level) * max(0.0, min(1.0, beat - end + 1))
        return tuple(c * level for c in colour)

    return paint


async def music_hiphop(robot, size=1.0, speed=1.0):
    """A hip-hop dance: nods to one side, to the other, then one heavy nod straight at you that stops dead, and again."""
    s = random.choice((-1, 1))
    body, hits = [(0.06, {}), (0.5, {"elbow": -8, "nod": 12, "turn": 5 * s})], []
    t = 0.5
    # elbow in the small nods, in the big one, after it, and the small ones' sides: the last bar is cut short
    for arm, drop, after, sides in ((-9, -17, -12, (s, -s)), (-12, -18, -18, (-s, s)), (-18, -20, -13, (s,))):
        for side in sides:
            low, its = t + 0.53, {"elbow": arm, "nod": -15, "turn": 9 * side, "tilt": 11 * side}
            t = low + 0.66
            body += [(low, its), (low + 0.12, its), (t, {"elbow": arm, "nod": 13, "turn": 3 * side, "tilt": 2 * side})]
            hits.append((low, 0.5, VIOLET if side == s else MAGENTA))
        low = t + 0.6
        t = low + 0.36 + 0.62 + random.uniform(-0.02, 0.03)
        body += [(low, {"elbow": drop, "nod": -18}), (low + 0.36, {"elbow": drop, "nod": -18}), (t, {"elbow": after, "nod": 13})]
        hits.append((low, 1.0, ORANGE))
    end = t + 1.2
    body.append((end, {}))  # its chin is up at you, cool; then home
    await Flow(
        body=body,
        light=[(0, _hits(hits, end))],
        beat=random.uniform(0.98, 1.0) / min(max(speed, 1.0), 1.15),  # slower, and it would last over 13 s
        size=size,
        follow=0.0,
    ).play(robot, "purple")
