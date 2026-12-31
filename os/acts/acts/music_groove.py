# Drawn by eye: a disco floor. A side on every beat, the head thrown against the hip, then along with it.
import random

from pai_act.flow import Flow, glow, run

ORANGE, MAGENTA, TURQUOISE = (1.0, 0.36, 0.0), (1.0, 0.0, 0.42), (0.0, 0.85, 0.62)


async def music_groove(robot, size=1.0, speed=1.0):
    """A disco dance: hips side to side, sinking low, coming up, a point up and one down across, a swirl, a last point up."""
    side = random.choice((-1, 1))
    much = random.uniform(0.94, 1.0)
    deep = random.uniform(-23, -20)
    first, second = random.sample((ORANGE, MAGENTA), 2)

    def hip(way, elbow, nod, wide=12.5, head=-12):
        return {"turn": wide * way * much * side, "tilt": head * way * much * side, "elbow": elbow, "nod": nod}

    # A point is one long line: here the head leans the way the hip goes.
    up = {"turn": 20 * side, "tilt": 12 * side, "elbow": 12, "nod": 15}
    down = {"turn": -17 * side, "tilt": -12 * side, "elbow": -11, "nod": -6}
    last = {"turn": -18 * side, "tilt": -12 * side, "elbow": 12, "nod": 16}
    await Flow(
        body=[
            # Down in four, a side on every beat, its face kept on you.
            (1, hip(1, 5, 7)),
            (2, hip(-1, -4, 11)),
            (3, hip(1, -13, 13)),
            (4, hip(-1, deep, 17)),
            # Up in four: two wide steps, the head swinging along now, a bounce in the first, and a gathering in.
            (5, hip(1, -13, 11, 14, 11)),
            (5.5, hip(0.7, -16, 6, 14, 11)),
            (6, hip(1, -7, 13, 14, 11)),
            (7, hip(-1, 4, 9, 14, 11)),
            (8, {"turn": -6 * side, "tilt": 0, "elbow": -3, "nod": 1}),
            # The point: up to one side, down across to the other.
            (9, up),
            (9.7, up | {"elbow": 10, "nod": 13}),
            (11, down),
            (11.3, down | {"nod": -8}),
            # The break: one slow swirl of the head, all the way round.
            (12, {"turn": -4 * side, "tilt": 0, "elbow": -18, "nod": -12}),
            (13, {"turn": 17 * side, "tilt": 10 * side, "elbow": -5, "nod": 3}),
            (14, {"turn": 4 * side, "tilt": 0, "elbow": 10, "nod": 16}),
            (15, {"turn": -14 * side, "tilt": -8 * side, "elbow": 1, "nod": 7}),
            # One more hip, and the last point, to the other side than the first.
            (16, hip(0.6, -4, 2)),
            (17, last),
            (18.1, last | {"elbow": 10, "nod": 13}),
            (19.8, {}),
        ],
        # A new colour on the beat, a softer one between; it goes round with the swirl.
        light=[
            (0, glow("warm", 0.35)),
            (0.8, glow(first), 0.2),
            (1.8, glow(second, 0.6), 0.2),
            (2.8, glow(first), 0.2),
            (3.8, glow(second, 0.6), 0.2),
            (4.8, glow(TURQUOISE), 0.2),
            (6.8, glow(first), 0.2),
            (7.8, glow(first, 0.35), 0.2),
            (8.7, glow(second), 0.3),
            (10.6, glow(TURQUOISE), 0.4),
            (11.6, run(MAGENTA, 4, 14, 0.15, way=side), 0.4),
            (15.8, glow(ORANGE, 0.5), 0.2),
            (16.7, glow(TURQUOISE), 0.3),
            (18.1, glow("warm", 0.35), 1.6),
        ],
        beat=0.536 / min(max(speed, 0.85), 1.05),
        size=min(size, 1.0),
        follow=0.1,
    ).play(robot, "orange", face="smile")
