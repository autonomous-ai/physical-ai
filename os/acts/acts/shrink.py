# Nobody's film: a dodge aside, two looks back from low down, the second from the corner of its eye.
import math
import random

from pai_act.flow import Flow, glow


async def shrink(robot, size=1.0, speed=1.0):
    """Ducks aside in a flash, snaps a short look back, ducks away again, checks once more from the corner of its eye, and comes up only bit by bit: scared."""
    side = random.choice((-1, 1))
    dodge = {"shoulder": -14, "elbow": -19, "nod": -4, "turn": 22 * side, "tilt": 12 * side}
    away = {"shoulder": -16, "elbow": -29, "nod": -7, "turn": 25 * side, "tilt": 12 * side}
    look = {"shoulder": -17, "elbow": -23, "nod": 5, "turn": 5 * side, "tilt": -8 * side}
    further = {"shoulder": -18, "elbow": -30, "nod": -9, "turn": 28 * side, "tilt": 6 * side}
    # The second look comes out of the corner of its eye: the body stays turned away and low.
    corner = {"shoulder": -17, "elbow": -25, "nod": 4, "turn": 14 * side, "tilt": 16 * side}
    wince = {"shoulder": -18, "elbow": -29, "nod": -4, "turn": 21 * side, "tilt": 11 * side}
    ice = (0.55, 0.82, 1)

    def eyes(level):
        # Only a slit of light at the top, wide awake.
        def paint(beat, pixel):
            light = 0.03 + (level - 0.03) * max(0, math.cos(math.tau * pixel / 32)) ** 2
            return tuple(light * part for part in ice)
        return paint

    await Flow(
        body=[
            (0.6, dodge), (1.0, away), (1.3, away | {"turn": 23 * side, "tilt": 9 * side}), (1.7, away),
            (2.25, look), (2.6, look), (3.2, further), (3.7, further | {"turn": 26 * side, "tilt": 9 * side}), (4.1, further),
            (4.9, corner), (5.6, corner | {"turn": 12 * side, "elbow": -24}), (6.0, wince), (6.6, wince),
            (7.8, {"shoulder": -12, "elbow": -17, "nod": 1, "turn": 11 * side, "tilt": 6 * side}),
            (8.4, {"shoulder": -11, "elbow": -16, "nod": 2, "turn": 9 * side, "tilt": 4 * side}),
            (10.4, {}),
        ],
        light=[
            (0, glow(ice, 1), 0.05), (0.35, glow(ice, 0.04), 0.45),
            (1.85, eyes(1), 0.25), (2.6, glow(ice, 0.03), 0.35),
            (4.3, eyes(0.8), 0.5), (5.6, glow(ice, 0.06), 0.3),
            (6.8, eyes(0.5), 1), (8.4, glow("warm", 0.35), 1.8),
        ],
        beat=min(1 / speed, 19.7 / 10.5),  # one move is 20 s at most, however slow it's asked
        size=size,
        follow=0.1,
    ).play(robot, "cyan")
