# 128 beats a minute, every accent on the beat. The build gets lower, smaller and quicker; one beat of nothing; the drop.
# The hips go one way and the head the other. The shoulder never moves: the elbow gives the height.
import random

from pai_act.flow import Flow, burst, fill, glow, over, run

BLUE, CYAN, WHITE = (0.0, 0.2, 1.0), (0.0, 0.75, 1.0), (1.0, 0.92, 0.85)
PINK, GREEN, YELLOW, PURPLE = (1.0, 0.0, 0.4), (0.0, 1.0, 0.15), (1.0, 0.7, 0.0), (0.6, 0.0, 1.0)


async def music_hype(robot, size=1.0, speed=1.0):
    """A festival dance: sways down, shivers quicker and quicker, stops dead, then throws itself wild from side to side."""
    side = random.choice((-1, 1))
    pace = min(max(speed, 0.85), 1.1)  # it stays a wild dance, whatever speed is asked
    much = random.uniform(0.95, 1.0)
    deep = random.uniform(-23, -21)
    a, b, c, d = random.sample((PINK, GREEN, YELLOW, PURPLE), 4)

    def at(turn, elbow, nod, tilt=None):
        return {"turn": turn * side * much, "tilt": (-turn if tilt is None else tilt) * side * much, "elbow": elbow, "nod": nod}

    await Flow(
        body=[
            # The build: a side on every beat, then on every half, lower and smaller, the face still on you.
            (1, at(13, -4, 8)), (2, at(-11, -11, 9)), (3, at(6.5, -16, 8)),
            (3.5, at(-4.5, -17, 9)), (4, at(5, -18, 7)), (4.5, at(-5, -19.5, 8)), (5, at(4.5, -20.5, 6)), (5.5, at(-3.5, -21.5, 5)),
            # A beat of nothing.
            (6, at(0, deep, 2)), (7, at(0, deep - 1, 0)),
            # The drop: a throw on every beat, high to both sides and low to both sides.
            (8, at(13, -6, 14, -12)), (9, at(-11, 11, 15, 12)), (10, at(12, -4, 2, -12)), (11, at(-11, -18, -6, 12)),
            # Two wide ones over two beats, the first high, the second low.
            (12, at(11, -3, 10, -11)), (13, at(20, 11, 14, -12)), (14, at(-3, -5, 6, 4)), (15, at(-20, -17, -8, 12)),
            # The head goes round, under and up.
            (16, at(0, -19, -14, 0)), (17, at(17, -4, 3, -8)),
            # Arms up, and a wave with them.
            (18, at(6, 10, 16, -10)), (19, at(-14, 11, 15.5, 12)), (20, at(-17, 10, 13, 12)), (20.6, at(-12, 9, 16, 8)),
            (22.4, {}),
        ],
        light=[
            (0, glow(BLUE, 0.4)), (0.4, fill(BLUE, 3, 0.9, 0.2), 0.4), (2.8, fill(CYAN, 2, 1, 0.35), 0.6), (4.4, glow(WHITE), 1.2),
            (5.8, glow("off"), 0.2),
            (7, burst(WHITE, 2, 0.35), 0.12),
            *((beat - 0.2, glow(colour), 0.25) for beat, colour in ((8, a), (9, b), (10, c), (11, d), (12, a), (13, c), (14, b), (15, d))),
            (15.6, over(run(b, 3, 12, 0.1, way=side), run(a, 3, 12, 0.1, way=-side)), 0.4),
            (17.7, glow(c), 0.3), (18.8, burst(WHITE, 3, 0.45), 0.15), (20.6, glow("warm", 0.35), 1.6),
        ],
        beat=0.469 / pace, size=min(size, 1.05) / max(1, pace) ** 1.6, follow=0.1,
    ).play(robot, "blue", face="open")
