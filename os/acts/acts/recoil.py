# Drawn by eye: a cat's nose and a thing that moves. It has its face right over it, whips back as far as the arm goes and
# keeps its eyes on it; creeps in by halves, starts half as far once more, looks hard, and it was nothing.
import random

from pai_act.flow import Flow, fill, glow

ICE = (0.75, 0.9, 1)


async def recoil(robot, size=1.0, speed=1.0):
    """Nose close to a thing, whips straight back from it, watches it warily, creeps closer, starts, then breathes out."""
    side = random.choice((-1, 1))
    w = random.uniform(-0.06, 0.06)

    def shape(elbow, nod, turn, tilt=0):
        return {"shoulder": 0, "elbow": elbow, "nod": nod, "turn": turn * side, "tilt": tilt * side}

    a = 0.9  # it moves!
    b = 3.0 + w  # dares
    c = 5.0 + w  # was that...?
    d = 6.3 + w  # it was nothing
    await Flow(
        body=[
            (0.6, shape(-15, -5, 6, 2)), (a, shape(-17, -4, 7, 2)),
            # The chin first, the whole arm after it; then the eyes come down on the thing from as far back as it gets.
            (a + 0.3, shape(-10, 7, 3)), (a + 0.87, shape(13, 9, -7, -5)),
            (a + 1.2, shape(12, -3, -6, -6)), (b, shape(9, -7, -9, -7)),
            # Closer, a stop, closer still, and stock-still, ready to be off.
            (b + 0.5, shape(0, -4, 1, -3)), (b + 0.85, shape(-1, -3, 1, -3)), (b + 1.45, shape(-13, 2, 6)), (c, shape(-15, 3, 6)),
            # Half a start, much smaller; it stays there, looks hard.
            (c + 0.4, shape(0, 5, -3, -4)), (c + 0.8, shape(-1, -4, 2, -2)), (d, shape(-4, -6, 5, 2)),
            # Up at you, and the held breath goes out.
            (d + 0.5, shape(3, 10, 0)), (d + 0.85, shape(2, 9, 0)), (d + 1.45, shape(-9, -4, 0, 3)), (d + 2.4, {}),
        ],
        # White with the start, small and cold while it watches, growing as it dares; warm fills it with the breath.
        light=[
            (0, glow("warm", 0.5)),
            (a, glow("white", 1), 0.12),
            (a + 1.1, glow(ICE, 0.4), 0.6),
            (b + 0.2, glow(ICE, 0.7), 0.9),
            (c, glow("white", 0.95), 0.15),
            (c + 0.5, glow(ICE, 0.5), 0.4),
            (d, fill("warm", 0.6, level=0.95, back=0.3), 0.3),
            (d + 1.0, glow("warm", 0.45), 0.9),
        ],
        beat=random.uniform(0.98, 1.02) / min(max(speed, 0.7), 1.15),  # no slower: one move is at most 13 s on the lamp
        size=min(size, 1.04),
        follow=0.0,
    ).play(robot, "white", face="open")
