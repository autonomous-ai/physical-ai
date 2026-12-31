# Drawn by eye: it sees something terrible. One jerk up and back, and from there its eyes can't leave it.
import math
import random

from pai_act.flow import Flow, glow

ICE = (0.8, 0.92, 1)


async def shock(robot, size=1.0, speed=1.0):
    """Jerks up and back from something, stares at it trembling, can't look away, then eases warily: shocked, can't believe it."""
    side = random.choice((-1, 1))
    # Bent over the thing; then the chin flies up first, the arm after it, and the eyes lock on it from up there.
    see = {"shoulder": 0, "elbow": -18, "nod": -3, "turn": 10 * side, "tilt": 0}
    flinch = {"elbow": -12, "nod": 10, "turn": 2 * side, "tilt": -2 * side}
    back = {"elbow": 13, "nod": 8, "turn": -8 * side, "tilt": -8 * side}
    s = 2.1 + random.uniform(-0.05, 0.05)

    def stare(much, elbow, nod):
        return {"elbow": elbow, "nod": nod, "turn": (7 - much) * side, "tilt": -8 * side}

    # It never sinks: the face stays high, and only the eyes come down on the thing, slowly.
    # Uneven, round a face that stays where it is: it shakes, it says no "no".
    first = [(s + 0.17 * i, stare(much, 11 - 0.4 * i, 3 - 0.8 * i)) for i, much in enumerate((4, 0, 3, -0.5, 4, 0, 1), 1)]
    # The truth of it comes home: one smaller start further back, and the shaking dies away.
    f = s + 1.7
    second = [(f + 0.17 * i, stare(much, 16, 1 - 1.2 * i)) for i, much in enumerate((7, 3.5, 6.5, 4, 5.5, 4), 1)]
    # Down only halfway, a stop, its eyes still on the thing.
    ease = {"elbow": 9, "nod": -8, "turn": 9 * side, "tilt": -4 * side}

    def quiver(beat, i):
        # As quick as the tremble, and only a little of it: no flashes.
        return glow(ICE, 0.5 + 0.1 * math.cos(math.tau * beat / 0.36))(beat, i)

    await Flow(
        body=[
            (0.6, see),
            (0.75, see),
            (1.07, flinch),
            (1.7, back),
            (s, stare(0, 11, 3)),
            *first,
            (s + 1.4, stare(0, 8, -3)),
            (f, stare(6, 16, 3)),
            *second,
            (f + 2.0, ease),
            (f + 2.4, ease | {"elbow": 8}),
            (f + 3.7, {}),
        ],
        # White with the jerk, icy and quivering in the stare, whiter at the second start; warm only on the way home.
        light=[
            (0, glow("warm", 0.4)),
            (0.75, glow("white", 1), 0.2),
            (s, quiver, 0.3),
            (f - 0.28, glow("white", 0.85), 0.25),
            (f + 0.1, quiver, 0.3),
            (f + 1.0, glow(ICE, 0.25), 0.9),
            (f + 2.4, glow("warm", 0.4), 1.3),
        ],
        beat=random.uniform(0.98, 1.03) / min(speed, 1.2),
        size=min(size, 1.04),
        follow=0.0,
    ).play(robot, "white", face="open")
