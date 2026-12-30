# Drawn by eye: a bang right beside it while it is quietly at its desk. It is snatched up and back, drops out of the way
# and freezes there; it dares one peep, the bang comes again, and it stays drawn back from it, stiff, until it is home.
import math
import random

from pai_act.flow import Flow, glow

ICE = (0.7, 0.87, 1)


async def startle(robot, size=1.0, speed=1.0):
    """Snatched back by a bang, ducks and freezes, peeps out, is jolted again and stays drawn back, wary: startled."""
    side = random.choice((-1, 1))
    w = random.uniform(-0.05, 0.05)

    def shape(elbow, nod, turn, tilt=0):
        return {"shoulder": 0, "elbow": elbow, "nod": nod, "turn": turn * side, "tilt": tilt * side}

    a = 0.8 + w  # bang
    b = a + 1.3  # down
    c = b + 2.15 + w  # again
    e = c + 2.15  # home

    def shiver(beat, i):
        # A light that trembles where the body can't be seen to: a small part of it, so no flashes.
        return glow(ICE, 0.6 + 0.12 * math.cos(math.tau * beat / 0.47))(beat, i)

    await Flow(
        body=[
            (0.55, shape(-10, -6, 4)), (a, shape(-10, -6, 5)),
            # The chin first, the whole arm after it, and it stops dead.
            (a + 0.4, shape(-1, 9, 0)), (a + 0.78, shape(12, 12, -7)), (b, shape(11, 11, -8)),
            # Down out of the way, but the eyes stay up: no tilt here, or it ponders.
            (b + 0.8, shape(-21, 14, -15)), (b + 1.5, shape(-18, 13, -13)),
            # It dares to look, and there it is again: back from it, and there it stays.
            (b + 1.9, shape(-13, 5, -2)), (c, shape(-13, 5, -1)),
            (c + 0.3, shape(-5, 14, -6)), (c + 0.72, shape(9, 13, -14, -2)),
            (c + 1.2, shape(9, 9, -14, -2)), (e, shape(7, 10, -13, -2)),
            (e + 1.2, {}),
        ],
        # White at each bang, cold and trembling between and after; warm only once it is home.
        light=[
            (0, glow("warm", 0.45)),
            (a, glow("white", 1), 0.08),
            (b + 0.2, shiver, 0.4),
            (c, glow("white", 1), 0.08),
            (c + 0.8, shiver, 0.4),
            (e + 0.75, glow("warm", 0.4), 0.45),
        ],
        beat=random.uniform(0.98, 1.02) / min(speed, 1.15),
        size=min(size, 1.04),
        follow=0.0,
    ).play(robot, "white", face="open")
