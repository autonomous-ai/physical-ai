# Learned from a silent film of 1921, public domain, picture by picture: a small boy looks round a corner to see
# whether anybody is there. One eye first, then all of his face, and he stays and watches.
# The slip back out of sight, the second look and the end are ours. Times are seconds.
import random

from pai_act.flow import Flow, glow, halves


async def peek(robot, size=1.0, speed=1.0):
    """Ducks down and goes dark, creeps up until half its light sees you, watches, is down again in a flash, takes one quick glimpse, and then comes all the way up."""
    side = random.choice((-1, 1))
    dim, lit = glow("warm", 0.04), glow("warm", 0.95)
    eye = halves(dim, lit) if side > 0 else halves(lit, dim)

    def up(high, far=0.0, look=12):
        """From crouched behind the edge (0) to its full height (1), its face on you all the time, a little from the side."""
        return {
            "shoulder": -21 + 27 * high,
            "elbow": -30 + 54 * high,
            "nod": look,
            "turn": -14 * far * side,
            "tilt": -20 * far * side,
        }

    await Flow(
        body=[
            (0.75, up(0.02, -0.7, 9)),  # down
            (1.05, up(0, -0.65, 9)),
            (1.45, up(0.12, -0.2)),  # one eye
            (2.2, up(0.44, 0.6)),  # and the face
            (3.0, up(0.38, 0.45, 10)),
            (3.9, up(0.52, 0.75, 14)),  # stays, and watches
            (4.6, up(0, -0.6, 8)),  # down!
            (5.3, up(0.05, -0.8, 11)),
            (5.75, up(0.3, 0.1, 14)),  # a quick glimpse
            (6.2, up(0, -0.7, 8)),  # down
            (6.8, up(0.04, -0.85, 11)),
            (8.0, up(0.55, 0.6, 14)),  # and up, slowly,
            (8.8, up(0.97, 0.1, 15)),  # all of it
            (9.9, {}),
        ],
        light=[
            (0, glow("warm", 0.35)),
            (0.1, dim, 0.45),
            (1.05, eye, 0.35),
            (1.9, lit, 0.5),
            (3.95, dim, 0.2),
            (5.35, eye, 0.2),
            (5.85, dim, 0.2),
            (6.9, eye, 0.5),
            (7.8, lit, 0.6),
            (9, glow("warm", 0.35), 0.8),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot)
