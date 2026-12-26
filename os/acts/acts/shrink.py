# Learned from: https://commons.wikimedia.org/wiki/File:Mimosa_pudica_(Sensitive_Plant)_vimeo.webm
# 0–4 s, Mem's, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
# Half-second beats. The leaflets zip shut on contact, the stem drops out of
# the way and stays there. One glance at the finger, and shut again.
import random

from pai_act.flow import Flow, glow


async def shrink(robot, size=1.0, speed=1.0):
    """Ducks down and aside at once, takes one quick look back and ducks again: scared."""
    side = random.choice((-1, 1))
    small = {"shoulder": -12, "elbow": -30, "nod": -17, "turn": 16 * side, "tilt": 22 * side}
    shiver = small | {"turn": 13 * side, "tilt": 17 * side}
    # Only the head comes up, askew. The body stays down, and on its own side.
    glance = {"shoulder": -12, "elbow": -25, "nod": 5, "turn": 8 * side, "tilt": -4 * side}
    ice = (0.44, 0.79, 1)

    await Flow(
        body=[
            (0.9, small | {"elbow": -19}), (1.5, small),
            (1.9, shiver), (2.3, small), (2.7, shiver), (3.1, small),
            (4.1, glance), (4.8, glance),
            (5.7, small), (6.9, small),
            (9.6, {}),
        ],
        light=[
            (0, glow(ice, 1), 0.1), (0.5, glow(ice, 0.22), 0.6),
            (3.6, glow(ice, 0.55), 0.5), (4.8, glow(ice, 0.2), 0.6),
            (7, glow(ice, 0.35), 2.4),  # the cold stays: a scared light follows
        ],
        beat=random.uniform(0.49, 0.5) / speed, size=size, follow=0.4,
    ).play(robot, "cyan")
